//! Rolls every start of every corpus course through the flow model and reports
//! how many reach a finish, and where the rest stop.
//!
//! Usage: `cargo run --release -p murmelbahn-lib --example flow_score [DIR]`

use murmelbahn_lib::app::course::SavedCourse;
use murmelbahn_lib::generate::catalogue::{Catalogue, Port};
use murmelbahn_lib::generate::flow::{Board, Outcome, roll};
use std::collections::{BTreeMap, HashMap};

fn main() {
    let dir = std::env::args()
        .nth(1)
        .unwrap_or_else(|| concat!(env!("CARGO_MANIFEST_DIR"), "/tests/test-data").to_string());
    let cat = Catalogue::shared();
    let mut paths: Vec<_> = std::fs::read_dir(&dir)
        .expect("corpus dir")
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "course"))
        .collect();
    paths.sort();

    let (mut courses, mut with_start, mut course_ok) = (0, 0, 0);
    let (mut starts, mut finished, mut outlets, mut outlets_finished) = (0, 0, 0, 0);
    let mut outcomes: BTreeMap<String, usize> = BTreeMap::new();
    let mut stop_kinds: HashMap<String, usize> = HashMap::new();
    for path in &paths {
        let Ok(course) = SavedCourse::from_path(path) else {
            continue;
        };
        courses += 1;
        let board = Board::from_course(&course.course);
        let mut any_start = false;
        let mut any_finish = false;
        for (i, tile) in board.tiles.iter().enumerate() {
            let Some(spec) = cat.get(&tile.kind) else {
                continue;
            };
            if !spec.is_start() {
                continue;
            }
            any_start = true;
            starts += 1;
            let choices = spec.next(Port::Outside, 0).len();
            let runs: Vec<_> = (0..choices)
                .map(|c| roll(&board, cat, i, c, &mut HashMap::new()))
                .collect();
            outlets += runs.len();
            outlets_finished += runs
                .iter()
                .filter(|r| r.outcome == Outcome::Finished)
                .count();
            if runs.iter().any(|r| r.outcome == Outcome::Finished) {
                finished += 1;
                any_finish = true;
                continue;
            }
            let run = runs.iter().max_by_key(|r| r.steps.len()).unwrap();
            *outcomes.entry(format!("{:?}", run.outcome)).or_default() += 1;
            if let Some(last) = run.steps.last() {
                let kind = format!("{:?}", board.tiles[last.tile].kind);
                *stop_kinds
                    .entry(format!("{:?} at {kind}", run.outcome))
                    .or_default() += 1;
            }
        }
        with_start += usize::from(any_start);
        course_ok += usize::from(any_finish);
    }
    println!(
        "{courses} courses, {with_start} with a start, {course_ok} with a start reaching a finish"
    );
    println!("{starts} starts, {finished} reach a finish through at least one outlet");
    println!("{outlets} start outlets, {outlets_finished} reach a finish");
    println!(
        "{} more starts come to rest in a piece",
        outcomes.get("Rest").copied().unwrap_or(0)
    );
    for (outcome, n) in &outcomes {
        println!("  {outcome}: {n}");
    }
    let mut stops: Vec<_> = stop_kinds.into_iter().collect();
    stops.sort_by_key(|(k, n)| (std::cmp::Reverse(*n), k.clone()));
    println!("most common last tiles of failing runs:");
    for (k, n) in stops.iter().take(40) {
        println!("  {n:5} {k}");
    }
}
