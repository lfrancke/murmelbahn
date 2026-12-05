//! Prints, for every corpus course that does not run to the end in the flow
//! model, why not and whether the course or the model is to blame, as
//! tab-separated lines: code, title, blame, reason, piece, kind, marbles,
//! finishing, steps of the furthest marble, pieces.
//!
//! Usage: `cargo run --release -p murmelbahn-lib --example course_reasons [DIR]`

use murmelbahn_lib::app::course::SavedCourse;
use murmelbahn_lib::generate::catalogue::Catalogue;
use murmelbahn_lib::generate::flow::{Board, Outcome, routes};
use murmelbahn_lib::generate::verdict::verdict;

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
    for path in &paths {
        let Ok(course) = SavedCourse::from_path(path) else {
            continue;
        };
        let board = Board::from_course(&course.course);
        let runs = routes(&board, cat);
        let Some(v) = verdict(&board, &runs, cat) else {
            continue;
        };
        let code = path.file_stem().unwrap().to_string_lossy();
        let title = course.course.meta_data().title.replace('\t', " ");
        let furthest = runs.iter().map(|(_, r)| r.steps.len()).max().unwrap_or(0);
        let finishing = runs
            .iter()
            .filter(|(_, r)| r.outcome == Outcome::Finished)
            .count();
        println!(
            "{code}\t{title}\t{:?}\t{:?}\t{}\t{}\t{}\t{finishing}\t{furthest}\t{}",
            v.blame,
            v.reason,
            v.piece.map(|p| p.to_string()).unwrap_or_default(),
            v.kind.map(|k| format!("{k:?}")).unwrap_or_default(),
            runs.len(),
            board.tiles.len(),
        );
    }
}
