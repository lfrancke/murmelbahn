//! Every straight rail end in the corpus sits on an exit of a tile in its cell,
//! given the exit table in `data/tiles.json` and the rotation rule in
//! `generate::flow`. The fixtures are local-only, so the test skips when they
//! are absent.

use murmelbahn_lib::app::course::SavedCourse;
use murmelbahn_lib::generate::catalogue::Catalogue;
use murmelbahn_lib::generate::flow::{Board, local_side};
use std::path::PathBuf;

#[test]
fn rail_ends_land_on_tile_exits() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/test-data");
    let Ok(entries) = std::fs::read_dir(&dir) else {
        eprintln!("tests/test-data not present, skipping");
        return;
    };
    let cat = Catalogue::load();
    let (mut ends, mut misses) = (0, Vec::new());
    for entry in entries.flatten() {
        let Ok(course) = SavedCourse::from_path(entry.path()) else {
            continue;
        };
        let board = Board::from_course(&course.course);
        for (cell, side) in board.rails.keys() {
            let tiles: Vec<_> = board.tiles.iter().filter(|t| t.cell == *cell).collect();
            if tiles.is_empty() {
                continue;
            }
            ends += 1;
            let on_exit = tiles.iter().any(|t| {
                cat.get(&t.kind)
                    .is_some_and(|s| s.exit(local_side(*side, t.rotation)).is_some())
            });
            if !on_exit {
                misses.push(format!(
                    "{} {cell:?} side {side}",
                    entry.file_name().to_string_lossy()
                ));
            }
        }
    }
    eprintln!("checked {ends} rail ends");
    assert!(misses.is_empty(), "{}", misses.join("\n"));
}
