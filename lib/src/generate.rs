//! Course generation: a tile catalogue, a marble-flow model to check courses,
//! and a builder that lays out new courses from a given inventory.
//!
//! [`generate`] and [`generate_all`] are the only ways to get a generated
//! course. Both write every candidate in the app's save format, read it back,
//! and keep it only if the parts it needs are in stock, every required piece
//! is in it, no rail runs through a piece or another rail, and every marble
//! reaches a finish with the speed model. Checks added later belong in
//! [`verify`], so no caller can skip them. The same stock, required pieces
//! and seed always give the same courses.

pub mod build;
pub mod catalogue;
pub mod flow;
pub mod v6;
pub mod verdict;

use crate::app::BillOfMaterials as AppBillOfMaterials;
use crate::app::course::SavedCourse;
use crate::app::layer::TileKind;
use crate::app::scene::{CELL_RADIUS, SMALL_STACKER_HEIGHT, Scene};
use crate::app::write::skytrax_course_bytes;
use crate::generate::build::{Plan, build_one, can_place, to_course};
use crate::generate::catalogue::{Catalogue, TileSpec};
use crate::generate::flow::{Board, Cell, Outcome, Run, Stop, routes};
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
    /// Seed of the attempt that built the course; the same seed and stock
    /// build it again.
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
}

/// What a run of attempts produced.
pub struct Generation {
    /// Distinct courses that passed every check, highest score first.
    pub courses: Vec<GeneratedCourse>,
    /// Attempts that ended in a complete layout.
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
        "no course passed the checks in {attempts} attempts ({complete} complete layouts, rejected: {rejected:?})"
    ))]
    NoCourse {
        attempts: u64,
        complete: usize,
        rejected: BTreeMap<Rejection, usize>,
    },

    /// The deadline passed before all attempts were made. No partial result
    /// is returned, because it would depend on the machine's speed.
    #[snafu(display("generating did not finish in time"))]
    TimedOut,
}

/// Seed of attempt `attempt` in a run started from `seed`.
fn attempt_seed(seed: u64, attempt: u64) -> u64 {
    seed.wrapping_mul(1_000_003).wrapping_add(attempt)
}

/// Checks that every required piece can be placed and is in stock, counting
/// each entry of `required` as one piece.
pub(crate) fn check_required(
    stock: &BillOfMaterials,
    required: &[TileKind],
    placeable: fn(&TileKind) -> bool,
) -> Result<(), GenerateError> {
    let mut needed: std::collections::HashMap<Element, i32> = std::collections::HashMap::new();
    for kind in required {
        if !placeable(kind) {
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

/// Tries up to `attempts` layouts with about `target_tiles` tiles from `stock`,
/// each containing every piece in `required` (one entry per piece), and
/// returns every distinct one that passes the checks.
pub fn generate_all(
    stock: &BillOfMaterials,
    required: &[TileKind],
    seed: u64,
    attempts: u64,
    target_tiles: usize,
) -> Result<Generation, GenerateError> {
    generate_all_until(stock, required, seed, attempts, target_tiles, None)
}

/// [`generate_all`] that gives up with [`GenerateError::TimedOut`] once
/// `deadline` has passed, checked before every attempt.
pub fn generate_all_until(
    stock: &BillOfMaterials,
    required: &[TileKind],
    seed: u64,
    attempts: u64,
    target_tiles: usize,
    deadline: Option<std::time::Instant>,
) -> Result<Generation, GenerateError> {
    check_required(stock, required, can_place)?;
    let cat = Catalogue::shared();
    let mut generation = Generation {
        courses: Vec::new(),
        complete: 0,
        rejected: BTreeMap::new(),
        truncated: false,
    };
    let mut seen = HashSet::new();
    for attempt in 0..attempts {
        if deadline.is_some_and(|d| std::time::Instant::now() >= d) {
            return Err(GenerateError::TimedOut);
        }
        let s = attempt_seed(seed, attempt);
        // Varying the size spreads the results between short and long courses.
        let target = target_tiles + (attempt as usize % 8);
        let Some(plan) = build_one(cat, &stock.elements, required, s, target) else {
            continue;
        };
        generation.complete += 1;
        match verify(plan, cat, stock, s) {
            Ok(course) => {
                let key: Vec<_> = course
                    .plan
                    .tiles
                    .iter()
                    .map(|t| (t.cell, format!("{:?}", t.kind), t.rotation, t.height))
                    .collect();
                if seen.insert(format!("{key:?}")) {
                    generation.courses.push(course);
                }
            }
            Err(why) => *generation.rejected.entry(why).or_default() += 1,
        }
    }
    generation
        .courses
        .sort_by_key(|c| std::cmp::Reverse(c.plan.score));
    Ok(generation)
}

/// The best course out of up to `attempts` layouts, or why there was none.
pub fn generate(
    stock: &BillOfMaterials,
    required: &[TileKind],
    seed: u64,
    attempts: u64,
    target_tiles: usize,
) -> Result<GeneratedCourse, GenerateError> {
    let generation = generate_all(stock, required, seed, attempts, target_tiles)?;
    generation
        .courses
        .into_iter()
        .next()
        .ok_or(GenerateError::NoCourse {
            attempts,
            complete: generation.complete,
            rejected: generation.rejected,
        })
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

    let app_bom = AppBillOfMaterials::from(
        SavedCourse::from_bytes(&bytes)
            .map_err(|_| Rejection::Reparse)?
            .course,
    );
    let needed = BillOfMaterials::try_from(app_bom).map_err(|_| Rejection::UnmappedElement)?;
    if stock.subtract(&needed).any_missing() {
        return Err(Rejection::PartsNotOwned);
    }

    if collides(&Scene::from_course(&parsed.course)) {
        return Err(Rejection::Collision);
    }

    let board = Board::from_course(&parsed.course);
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
fn one_shot_reused(board: &Board, cat: &Catalogue, runs: &[Run]) -> bool {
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
fn collides(scene: &Scene) -> bool {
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
    use crate::generate::flow::{PlacedTile, Step};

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
                    time: 0.0,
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

    fn starter_stock() -> BillOfMaterials {
        stock_of(&["starter"])
    }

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

    /// A generated course with a required action piece contains it, and its
    /// marbles all finish or set others free that finish.
    fn generates_with(sets: &[&str], kind: TileKind) {
        let stock = stock_of(sets);
        let course = generate(&stock, std::slice::from_ref(&kind), 3, 3000, 12)
            .unwrap_or_else(|e| panic!("a course with a {kind:?}: {e}"));
        assert!(course.plan.tiles.iter().any(|t| t.kind == kind));
        let board = Board::from_course(&course.course.course);
        let runs = routes(&board, Catalogue::shared());
        assert!(runs.iter().any(|(_, r)| r.outcome == Outcome::Finished));
        assert!(
            runs.iter()
                .all(|(_, r)| matches!(r.outcome, Outcome::Finished | Outcome::Released))
        );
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
        let stock = stock_of(&["pro_starter_vertical"]);
        let generation = generate_all(&stock, &[], 7, 1500, 12).expect("generates");
        let course = generation
            .courses
            .iter()
            .find(|c| c.plan.tiles.iter().any(|t| t.tower.is_some()))
            .expect("a course with a tower");
        let scene = Scene::from_course(&course.course.course);
        let on_tower = course
            .plan
            .tiles
            .iter()
            .find(|t| t.tower.is_some())
            .unwrap();
        let placed = scene
            .tiles
            .iter()
            .find(|t| t.cell == [on_tower.cell.0, on_tower.cell.1] && t.kind == on_tower.kind)
            .expect("tile on the tower is placed");
        assert_eq!(placed.level, on_tower.height);
        assert!(scene.tiles.iter().any(|t| matches!(
            t.kind,
            TileKind::StackerTowerClosed | TileKind::StackerTowerOpened
        )));
        assert_scene_consistent(course);
    }

    /// With a clear layer in stock, some courses start on one held by three
    /// pillars; the course writes, reads back with the layer and pillars, and
    /// keeps its rails on the tiles' exits.
    #[test]
    fn courses_start_on_clear_layers() {
        let stock = stock_of(&["starter_xxl"]);
        let generation = generate_all(&stock, &[], 7, 1500, 12).expect("generates");
        let course = generation
            .courses
            .iter()
            .find(|c| !c.plan.layers.is_empty())
            .expect("a course with a clear layer");
        let scene = Scene::from_course(&course.course.course);
        let layer = &course.plan.layers[0];
        assert!(
            scene
                .layers
                .iter()
                .any(|l| l.kind == crate::app::layer::LayerKind::LargeLayer
                    && l.cell == [layer.center.0, layer.center.1]
                    && l.upper == layer.height + 1)
        );
        assert_eq!(scene.pillars.len(), 3);
        assert!(
            scene
                .pillars
                .iter()
                .all(|p| p.lower == 0 && p.upper == layer.height)
        );
        let on_layer: Vec<_> = course
            .plan
            .tiles
            .iter()
            .filter(|t| t.layer.is_some())
            .collect();
        assert!(!on_layer.is_empty());
        for tile in on_layer {
            assert!(
                scene
                    .tiles
                    .iter()
                    .any(|t| t.cell == [tile.cell.0, tile.cell.1]
                        && t.kind == tile.kind
                        && t.level == tile.height)
            );
        }
        assert_scene_consistent(course);
    }

    /// A required drop stands on a clear layer over a catch on the plate;
    /// the marble falls through the layer into the catch and goes on.
    #[test]
    fn a_drop_hands_the_marble_to_a_catch_below() {
        generates_with(&["starter_xxl"], TileKind::Drop);
        let stock = stock_of(&["starter_xxl"]);
        let course =
            generate(&stock, &[TileKind::Drop], 3, 3000, 12).expect("a course with a drop");
        let drop = course
            .plan
            .tiles
            .iter()
            .find(|t| t.kind == TileKind::Drop)
            .unwrap();
        assert!(drop.layer.is_some());
        assert!(course.plan.tiles.iter().any(|t| t.kind == TileKind::Catch
            && t.cell == drop.cell
            && t.height == drop.height - 7));
        let board = Board::from_course(&course.course.course);
        let runs = routes(&board, Catalogue::shared());
        let through = runs.iter().any(|(_, r)| {
            r.steps.windows(2).any(|w| {
                board.tiles[w[0].tile].kind == TileKind::Drop
                    && board.tiles[w[1].tile].kind == TileKind::Catch
            })
        });
        assert!(through, "a marble falls from the drop into the catch");
        assert_scene_consistent(&course);
    }

    #[test]
    fn a_cascade_lifts_the_marble_on() {
        generates_with(&["starter_xxl", "action_cascade"], TileKind::Cascade);
    }

    #[test]
    fn a_cannon_shoots_a_marble_on() {
        generates_with(&["starter"], TileKind::Cannon);
    }

    #[test]
    fn a_splash_sends_three_marbles_on() {
        generates_with(&["starter_xxl", "action_focus"], TileKind::Splash);
    }

    #[test]
    fn the_same_seed_gives_the_same_courses() {
        let stock = starter_stock();
        let bytes = |g: Generation| g.courses.into_iter().map(|c| c.bytes).collect::<Vec<_>>();
        let first = bytes(generate_all(&stock, &[], 11, 300, 12).expect("runs"));
        let second = bytes(generate_all(&stock, &[], 11, 300, 12).expect("runs"));
        assert!(!first.is_empty());
        assert_eq!(first, second);
    }

    #[test]
    fn a_passed_deadline_stops_without_a_partial_result() {
        let stock = starter_stock();
        let past = std::time::Instant::now();
        assert!(matches!(
            generate_all_until(&stock, &[], 11, 300, 12, Some(past)),
            Err(GenerateError::TimedOut)
        ));
    }

    #[test]
    fn required_pieces_end_up_in_the_course() {
        let stock = starter_stock();
        let course =
            generate(&stock, &[TileKind::Cross], 3, 800, 12).expect("a course with a cross");
        assert!(course.plan.tiles.iter().any(|t| t.kind == TileKind::Cross));
    }

    #[test]
    fn unplaceable_or_missing_required_pieces_are_refused() {
        let stock = starter_stock();
        assert!(matches!(
            generate_all(&stock, &[TileKind::Volcano], 1, 10, 12),
            Err(GenerateError::CannotPlace { .. })
        ));
        assert!(matches!(
            generate_all(&stock, &vec![TileKind::Cross; 50], 1, 10, 12),
            Err(GenerateError::NotInStock { .. })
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

    #[test]
    fn a_starter_set_course_passes_and_every_marble_finishes() {
        let stock = starter_stock();

        let course = generate(&stock, &[], 7, 400, 12).expect("a course");

        let board = Board::from_course(&course.course.course);
        let runs = routes(&board, Catalogue::shared());
        assert!(runs.iter().any(|(_, r)| r.outcome == Outcome::Finished));
        assert!(
            runs.iter()
                .all(|(_, r)| matches!(r.outcome, Outcome::Finished | Outcome::Released))
        );
        assert!(!course.marbles.is_empty());
    }
}
