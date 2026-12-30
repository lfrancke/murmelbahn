//! Why a course does not run to the end in the flow model, and whether that is
//! down to the course itself or to the model.
//!
//! The course is blamed only when the model cannot be the cause: no start, no
//! finish, nothing at the start, or a marble leaving a piece towards cells with
//! no piece at any height it could fall to. A marble the model loses next to a
//! piece it does not know how to reach blames the model, because the model
//! also says "nothing attached" for drops and throws it does not follow.

use crate::app::layer::TileKind;
use crate::generate::catalogue::{Catalogue, Port};
use crate::generate::flow::{
    Board, Cell, Run, Stop, is_finish, neighbour, throw_misses, world_side,
};
use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Blame {
    /// The course cannot run to the end as built, in the app either.
    Course,
    /// The model loses the marble; the course may well work.
    Model,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Reason {
    NoStart,
    /// No start has anything attached to any of its outlets.
    NothingAtStart,
    NoFinish,
    /// The marble leaves `piece` towards cells with no piece at any height
    /// it could reach.
    OpenEnd,
    /// A rail from `piece` leads to a cell without any piece.
    RailToNowhere,
    /// The marble falls through `piece` and nothing is below it in its cell.
    NothingBelow,
    /// Two marbles run into each other. The app stops both as well.
    Collision,
    /// Too slow to climb on, the marble rolls back onto the trampoline it
    /// bounced off and stays on its mat, as it does in the app.
    StuckOnTrampoline,
    /// A further marble reaches a cannon that has already fired. The app
    /// reloads the cannon by itself, a real one fires once.
    CannonFired,
    /// A marble waits in `piece`, which holds marbles until more of them
    /// arrive.
    Waiting,
    /// The catapult `piece` throws the marble to where nothing takes it.
    ThrowMisses,
    NotModelled,
    HeightMismatch,
    TooSlow,
    NothingAttached,
    RestBeforeFinish,
    Loop,
    Fall,
    RailEnd,
    /// The furthest marble ends without a stop the model can name.
    Stops,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Verdict {
    pub blame: Blame,
    pub reason: Reason,
    /// Position in the scene's tiles of the piece the reason is about: where
    /// the marble is lost, or the start.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub piece: Option<usize>,
    /// Kind of the piece the reason names: the unmodelled piece, the piece a
    /// marble rests in, or `piece`'s kind.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<TileKind>,
}

impl Verdict {
    fn course(reason: Reason, piece: Option<usize>, board: &Board) -> Verdict {
        Verdict {
            blame: Blame::Course,
            reason,
            piece,
            kind: piece.map(|p| board.tiles[p].kind.clone()),
        }
    }
}

/// Kinds that put marbles into a course, also those without path data.
pub(crate) fn is_start_kind(kind: &TileKind, cat: &Catalogue) -> bool {
    cat.get(kind).is_some_and(|s| s.is_start())
        || matches!(
            kind,
            TileKind::Starter | TileKind::KstStarter | TileKind::DomeStarter | TileKind::Spinner
        )
}

/// How far a marble leaving a piece sideways can fly, in cells: the flow
/// model throws up to 3, the catapult further.
const REACH: usize = 4;

/// Whether a marble leaving `cell` over `side` from `height` has nothing to
/// land on: the next cell has no piece at all, and the cells beyond in that
/// direction none below the marble.
fn empty_ahead(board: &Board, cell: Cell, side: u8, height: i32) -> bool {
    let mut at = neighbour(cell, side);
    if board.tiles.iter().any(|t| t.cell == at) {
        return false;
    }
    for _ in 1..REACH {
        at = neighbour(at, side);
        if board
            .tiles
            .iter()
            .any(|t| t.cell == at && t.height <= height)
        {
            return false;
        }
    }
    true
}

/// `None` when a marble ends on purpose (see [`Run::ends_on_purpose`]).
pub fn verdict(board: &Board, runs: &[(usize, Run)], cat: &Catalogue) -> Option<Verdict> {
    if runs.iter().any(|(_, r)| r.ends_on_purpose()) {
        return None;
    }
    let starts: Vec<usize> = (0..board.tiles.len())
        .filter(|&i| is_start_kind(&board.tiles[i].kind, cat))
        .collect();
    if starts.is_empty() {
        return Some(Verdict::course(Reason::NoStart, None, board));
    }
    let has_finish = board.tiles.iter().any(|t| is_finish(&t.kind));
    if runs.is_empty() {
        let open = starts.iter().all(|&s| start_open(board, cat, s));
        return Some(if open {
            Verdict::course(Reason::NothingAtStart, Some(starts[0]), board)
        } else {
            Verdict {
                blame: Blame::Model,
                reason: Reason::NothingAttached,
                piece: Some(starts[0]),
                kind: Some(board.tiles[starts[0]].kind.clone()),
            }
        });
    }
    // The furthest marble the model loses. A run that sets marbles free ends
    // without a stop, so it only counts when no run has one.
    let (start, run) = runs
        .iter()
        .filter(|(_, r)| r.stop.is_some())
        .reduce(furthest)
        .or_else(|| runs.iter().reduce(furthest))
        .expect("runs is not empty");
    let mut route = route_verdict(board, cat, *start, run);
    // Marbles that wait roll on once more arrive, so that is what the course
    // needs, unless the model lost the marbles they wait for.
    if route.blame == Blame::Course
        && let Some(waiting) = runs.iter().filter(|(_, r)| r.waits()).reduce(furthest)
    {
        let (start, run) = runs
            .iter()
            .filter(|(_, r)| r.stop.is_some())
            .filter(|(s, r)| route_verdict(board, cat, *s, r).blame == Blame::Model)
            .reduce(furthest)
            .unwrap_or(waiting);
        route = route_verdict(board, cat, *start, run);
    }
    if !has_finish && route.blame == Blame::Course {
        return Some(Verdict::course(Reason::NoFinish, None, board));
    }
    Some(route)
}

/// The run with more steps, the earlier one on a tie.
fn furthest<'a>(a: &'a (usize, Run), b: &'a (usize, Run)) -> &'a (usize, Run) {
    if b.1.steps.len() > a.1.steps.len() {
        b
    } else {
        a
    }
}

/// Every outlet of start `s` leads to empty cells, or it has no path data and
/// no neighbour at all.
fn start_open(board: &Board, cat: &Catalogue, s: usize) -> bool {
    let t = &board.tiles[s];
    match cat.get(&t.kind) {
        Some(spec) => spec.next(Port::Outside, 0).iter().all(|tr| match tr.to {
            Port::Side(local) => {
                empty_ahead(board, t.cell, world_side(local, t.rotation), t.height)
            }
            _ => false,
        }),
        None => false,
    }
}

fn route_verdict(board: &Board, cat: &Catalogue, start: usize, run: &Run) -> Verdict {
    let last = run.steps.last();
    let piece = last.map_or(start, |s| s.tile);
    let t = &board.tiles[piece];
    let model = |reason: Reason, kind: TileKind| Verdict {
        blame: Blame::Model,
        reason,
        piece: Some(piece),
        kind: Some(kind),
    };
    let own = t.kind.clone();
    match &run.stop {
        // A marble in the air (thrown, bounced) may have further to go than
        // the cells checked here.
        Some(Stop::NothingAttached { side }) => {
            let flying = last.is_some_and(|s| s.flight);
            if flying && throw_misses(board, cat, piece, *side) {
                Verdict::course(Reason::ThrowMisses, Some(piece), board)
            } else if !flying && empty_ahead(board, t.cell, *side, t.height) {
                Verdict::course(Reason::OpenEnd, Some(piece), board)
            } else {
                model(Reason::NothingAttached, own)
            }
        }
        Some(Stop::RailEnd) => {
            let left = last.and_then(|s| s.left);
            let nowhere = left
                .and_then(|side| board.rails.get(&(t.cell, side)))
                .is_some_and(|links| {
                    links
                        .iter()
                        .all(|l| !board.tiles.iter().any(|o| o.cell == l.to.0))
                });
            if nowhere {
                Verdict::course(Reason::RailToNowhere, Some(piece), board)
            } else {
                model(Reason::RailEnd, own)
            }
        }
        Some(Stop::Fall) => {
            let through = last.is_some_and(|s| s.left.is_none());
            let below = board
                .tiles
                .iter()
                .any(|o| o.cell == t.cell && o.height < t.height);
            if below || !through {
                model(Reason::Fall, own)
            } else {
                Verdict::course(Reason::NothingBelow, Some(piece), board)
            }
        }
        Some(Stop::Collision { .. }) => Verdict::course(Reason::Collision, Some(piece), board),
        Some(Stop::Waiting { .. }) => Verdict::course(Reason::Waiting, Some(piece), board),
        Some(Stop::StuckOnTrampoline { .. }) => {
            Verdict::course(Reason::StuckOnTrampoline, Some(piece), board)
        }
        Some(Stop::NotModelled { kind }) => model(Reason::NotModelled, kind.clone()),
        Some(Stop::RestBeforeFinish {
            kind: TileKind::Cannon,
        }) => Verdict::course(Reason::CannonFired, Some(piece), board),
        Some(Stop::RestBeforeFinish { kind }) => model(Reason::RestBeforeFinish, kind.clone()),
        Some(Stop::HeightMismatch { .. }) => model(Reason::HeightMismatch, own),
        Some(Stop::TooSlow { .. }) => model(Reason::TooSlow, own),
        Some(Stop::Loop) => model(Reason::Loop, own),
        None => model(Reason::Stops, own),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::course::SavedCourse;
    use crate::generate::flow::routes;

    /// The verdict for a corpus course, or `None` when the local-only corpus
    /// is not present, as in CI.
    fn of(code: &str) -> Option<Option<Verdict>> {
        let path = format!(
            "{}/tests/test-data/{code}.course",
            env!("CARGO_MANIFEST_DIR")
        );
        if !std::path::Path::new(&path).exists() {
            eprintln!("{path} not present, skipping");
            return None;
        }
        let course = SavedCourse::from_path(&path).expect("corpus course").course;
        let board = Board::from_course(&course);
        let cat = Catalogue::shared();
        Some(verdict(&board, &routes(&board, cat), cat))
    }

    #[test]
    fn a_course_without_a_start_blames_the_course() {
        let Some(v) = of("OS9QUH62RD") else { return };
        let v = v.expect("does not run");
        assert_eq!((v.blame, v.reason), (Blame::Course, Reason::NoStart));
    }

    #[test]
    fn a_marble_rolling_back_onto_a_trampoline_blames_the_course() {
        // The app loses this marble the same way: over the trampoline, up a
        // slope it cannot climb, and back onto the mat.
        let Some(v) = of("RVNU8SN7OP") else { return };
        let Some(v) = v else {
            panic!("RVNU8SN7OP runs to the end");
        };
        assert_eq!(
            (v.blame, v.reason, v.kind),
            (
                Blame::Course,
                Reason::StuckOnTrampoline,
                Some(TileKind::Trampolin0)
            )
        );
    }

    #[test]
    fn a_course_that_runs_has_no_verdict() {
        if let Some(v) = of("W9M3TKXB26") {
            assert_eq!(v, None);
        }
    }

    fn placed(
        kind: TileKind,
        cell: Cell,
        rotation: i32,
        height: i32,
    ) -> crate::generate::flow::PlacedTile {
        crate::generate::flow::PlacedTile {
            cell,
            kind,
            rotation,
            height,
        }
    }

    #[test]
    fn a_starter_with_nothing_around_it_blames_the_course() {
        let board = Board {
            tiles: vec![
                placed(TileKind::Starter, (0, 0), 0, 4),
                placed(TileKind::GoalBasin, (5, 5), 0, 0),
            ],
            ..Board::default()
        };
        let cat = Catalogue::shared();
        let v = verdict(&board, &routes(&board, cat), cat).expect("does not run");
        assert_eq!(
            (v.blame, v.reason, v.piece),
            (Blame::Course, Reason::NothingAtStart, Some(0))
        );
    }

    #[test]
    fn a_marble_that_waits_for_others_blames_the_course() {
        let board = Board {
            tiles: vec![
                placed(TileKind::CarouselSameExits, (0, 0), 0, 0),
                placed(TileKind::Starter, neighbour((0, 0), 0), 3, 1),
                placed(TileKind::GoalBasin, neighbour((0, 0), 5), 0, 0),
            ],
            ..Board::default()
        };
        let cat = Catalogue::shared();
        let v = verdict(&board, &routes(&board, cat), cat).expect("does not run");
        assert_eq!(
            (v.blame, v.reason, v.piece),
            (Blame::Course, Reason::Waiting, Some(0))
        );
    }

    /// Who is to blame for a catapult's throw with `kind` the given cells on.
    fn throw_past(kind: TileKind, cells: i32, height: i32) -> Blame {
        let board = Board {
            tiles: vec![
                placed(TileKind::Starter, (0, 0), 0, 1),
                placed(TileKind::Catapult, (0, -1), 3, 0),
                placed(kind, (0, -1 - cells), 0, height),
                placed(TileKind::GoalBasin, (9, 9), 0, 0),
            ],
            ..Board::default()
        };
        let cat = Catalogue::shared();
        let v = verdict(&board, &routes(&board, cat), cat).expect("does not run");
        assert_eq!(v.piece, Some(1));
        v.blame
    }

    #[test]
    fn a_throw_that_clearly_misses_blames_the_course() {
        assert_eq!(throw_past(TileKind::Catch, 1, 4), Blame::Course);
        // The app shows both: a marble hops out of a curve, and flies over a
        // catch two cells on that is seven small stackers up.
        assert_eq!(throw_past(TileKind::Curve, 3, 4), Blame::Course);
        // Seven up three cells on is just out of reach.
        assert_eq!(throw_past(TileKind::Catch, 3, 7), Blame::Model);
        assert_eq!(throw_past(TileKind::Spiral, 3, 0), Blame::Model);
    }

    #[test]
    fn an_unmodelled_piece_blames_the_model_and_names_it() {
        let cat = Catalogue::shared();
        let mut found = None;
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/test-data");
        if !std::path::Path::new(dir).exists() {
            eprintln!("{dir} not present, skipping");
            return;
        }
        let mut paths: Vec<_> = std::fs::read_dir(dir)
            .expect("corpus")
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "course"))
            .collect();
        paths.sort();
        for path in paths {
            let Ok(course) = SavedCourse::from_path(&path) else {
                continue;
            };
            let board = Board::from_course(&course.course);
            let runs = routes(&board, cat);
            if let Some(v) = verdict(&board, &runs, cat).filter(|v| v.reason == Reason::NotModelled)
            {
                found = Some((v, board));
                break;
            }
        }
        let (v, board) = found.expect("the corpus has a course stopped by an unmodelled piece");
        assert_eq!(v.blame, Blame::Model);
        let piece = v.piece.expect("names the piece");
        assert!(cat.get(&board.tiles[piece].kind).is_none() || v.kind.is_some());
    }
}
