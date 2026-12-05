//! Rolls one marble out of every start of every corpus course through the flow
//! model and reports how many reach a finish, how many come to rest on
//! purpose, why the others stop, and which unmodelled pieces block the most
//! courses.
//!
//! Usage: `cargo run --release -p murmelbahn-lib --example flow_score [DIR]`

use murmelbahn_lib::app::course::SavedCourse;
use murmelbahn_lib::app::layer::TileKind;
use murmelbahn_lib::generate::catalogue::Catalogue;
use murmelbahn_lib::generate::flow::{Board, Outcome, Stop, routes};
use std::collections::{BTreeMap, BTreeSet, HashMap};

fn main() {
    let dir = std::env::args()
        .nth(1)
        .unwrap_or_else(|| concat!(env!("CARGO_MANIFEST_DIR"), "/tests/test-data").to_string());
    // BOUNCES="Catch:0,Cascade:0" tries bounce-back rules without editing
    // data/tile_catches.json.
    let mut catalogue = Catalogue::load();
    if let Ok(spec) = std::env::var("BOUNCES") {
        for item in spec.split(',').filter(|s| !s.is_empty()) {
            let (kind, sides) = item.split_once(':').expect("KIND:SIDES");
            let kind: TileKind =
                serde_json::from_value(serde_json::Value::String(kind.into())).expect("tile kind");
            let sides = sides.split('+').map(|s| s.parse().expect("side")).collect();
            catalogue.set_bounces(&kind, sides);
        }
    }
    let cat = &catalogue;
    let mut paths: Vec<_> = std::fs::read_dir(&dir)
        .expect("corpus dir")
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "course"))
        .collect();
    paths.sort();

    let (mut courses, mut with_start, mut course_ok) = (0, 0, 0);
    let (mut starts, mut finished, mut resting, mut triggering) = (0, 0, 0, 0);
    let (mut freed, mut freed_finished) = (0, 0);
    let mut reasons: BTreeMap<&'static str, usize> = BTreeMap::new();
    let mut blocking: HashMap<String, usize> = HashMap::new();
    for path in &paths {
        let Ok(course) = SavedCourse::from_path(path) else {
            continue;
        };
        courses += 1;
        let board = Board::from_course(&course.course);
        let runs = routes(&board, cat);
        if runs.is_empty() {
            continue;
        }
        with_start += 1;
        let mut course_blockers = BTreeSet::new();
        let mut complete = false;
        for (_, run) in &runs {
            if run.released_by.is_some() {
                freed += 1;
                if run.outcome == Outcome::Finished {
                    freed_finished += 1;
                    complete = true;
                }
                continue;
            }
            starts += 1;
            match (&run.outcome, &run.stop) {
                (Outcome::Released, _) => {
                    triggering += 1;
                }
                (Outcome::Finished, _) => {
                    finished += 1;
                    complete = true;
                }
                (Outcome::Rest, None) => {
                    resting += 1;
                    complete = true;
                }
                (_, Some(stop)) => {
                    *reasons.entry(reason_name(stop)).or_default() += 1;
                    if let Stop::NotModelled { kind } = stop {
                        course_blockers.insert(format!("{kind:?}"));
                    }
                }
                (_, None) => *reasons.entry("unexplained").or_default() += 1,
            }
        }
        course_ok += usize::from(complete);
        if !complete {
            for kind in course_blockers {
                *blocking.entry(kind).or_default() += 1;
            }
        }
    }
    println!(
        "{courses} courses, {with_start} with a start, {course_ok} where a marble finishes or rests on purpose"
    );
    println!(
        "{starts} starts: {finished} finish, {resting} come to rest on purpose, {triggering} set off a release"
    );
    println!("{freed} released marbles, {freed_finished} of them finish");
    println!("why the other starts stop:");
    for (reason, n) in &reasons {
        println!("  {reason}: {n}");
    }
    let mut ranked: Vec<_> = blocking.into_iter().collect();
    ranked.sort_by_key(|(k, n)| (std::cmp::Reverse(*n), k.clone()));
    println!("unmodelled pieces by courses they block (no start completes):");
    for (kind, n) in ranked.iter().take(25) {
        println!("  {n:4} {kind}");
    }
}

fn reason_name(stop: &Stop) -> &'static str {
    match stop {
        Stop::NotModelled { .. } => "piece not modelled",
        Stop::NothingAttached { .. } => "nothing attached",
        Stop::HeightMismatch { .. } => "height mismatch",
        Stop::RailEnd => "rail end without a piece",
        Stop::Fall => "fall with nothing below",
        Stop::Loop => "loop",
        Stop::RestBeforeFinish { .. } => "rest before an unreached finish",
    }
}
