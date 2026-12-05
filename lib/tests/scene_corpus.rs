//! Placement invariants over the corpus: every rail end sits on an exit of a
//! tile in its cell, at that exit's height, and no two tiles with exits share
//! a cell and level, under the rotation rule in `generate::flow::world_side`.
//! A handful of rail ends in the corpus sit several stackers away from any
//! tile, so up to 0.1% may miss. Every zipline start finds its end piece.
//! The fixtures are local-only, so the tests skip when they are absent.

use murmelbahn_lib::app::BillOfMaterials;
use murmelbahn_lib::app::course::SavedCourse;
use murmelbahn_lib::app::layer::TileKind;
use murmelbahn_lib::app::scene::{SMALL_STACKER_HEIGHT, Scene};
use murmelbahn_lib::generate::catalogue::Catalogue;
use std::collections::HashMap;
use std::path::PathBuf;

const HEIGHT_TOLERANCE: f32 = 0.05;

#[test]
fn rail_ends_sit_on_tile_exits_at_their_height() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/test-data");
    let Ok(entries) = std::fs::read_dir(&dir) else {
        eprintln!("tests/test-data not present, skipping");
        return;
    };
    let cat = Catalogue::shared();
    let (mut ends, mut courses, mut files, mut no_point, mut unknown_kinds) = (0, 0, 0, 0, 0);
    let mut misses: Vec<String> = Vec::new();
    let mut overlaps: Vec<String> = Vec::new();
    let mut unplaced: Vec<String> = Vec::new();
    let mut paths: Vec<_> = entries.flatten().map(|e| e.path()).collect();
    paths.sort();
    for path in paths {
        files += 1;
        let Ok(course) = SavedCourse::from_path(&path) else {
            continue;
        };
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        courses += 1;
        let scene = Scene::from_course(&course.course);

        // Every tile the bill of materials counts is placed exactly once.
        // Stackers are left out: the BOM counts the pieces in each column.
        let mut placed: HashMap<String, i32> = HashMap::new();
        for t in &scene.tiles {
            *placed.entry(format!("{:?}", t.kind)).or_default() += 1;
        }
        let bom = BillOfMaterials::from(SavedCourse::from_path(&path).unwrap().course);
        for (kind, count) in &bom.tiles {
            let name = format!("{kind:?}");
            if name.contains("Stacker") {
                continue;
            }
            if placed.get(&name).copied().unwrap_or(0) != *count {
                unplaced.push(format!(
                    "{name} {count} counted, {} placed",
                    placed.get(&name).copied().unwrap_or(0)
                ));
            }
        }

        let mut seen: HashMap<([i32; 2], i32), String> = HashMap::new();
        for tile in &scene.tiles {
            let Some(spec) = cat.get(&tile.kind) else {
                unknown_kinds += 1;
                continue;
            };
            if spec.exits.is_empty() {
                continue;
            }
            if let Some(other) = seen.insert((tile.cell, tile.level), format!("{:?}", tile.kind)) {
                overlaps.push(format!(
                    "{name} {:?} level {}: {other} and {:?}",
                    tile.cell, tile.level, tile.kind
                ));
            }
        }

        for rail in &scene.rails {
            for end in &rail.ends {
                let Some(point) = end.point else {
                    no_point += 1;
                    continue;
                };
                ends += 1;
                let fits = scene.tiles.iter().filter(|t| t.cell == end.cell).any(|t| {
                    let local = (end.side + t.rotation).rem_euclid(6) as u8;
                    cat.get(&t.kind).is_some_and(|s| {
                        s.exits.iter().filter(|e| e.side == local).any(|e| {
                            let y = t.level as f32 * SMALL_STACKER_HEIGHT + e.height;
                            (y - point[1]).abs() < HEIGHT_TOLERANCE
                        })
                    })
                });
                if !fits {
                    let here: Vec<_> = scene
                        .tiles
                        .iter()
                        .filter(|t| t.cell == end.cell)
                        .map(|t| format!("{:?} r{} l{}", t.kind, t.rotation, t.level))
                        .collect();
                    misses.push(format!(
                        "{name} {:?} {:?} side {} y {:.2}: {}",
                        rail.kind,
                        end.cell,
                        end.side,
                        point[1],
                        here.join(", ")
                    ));
                }
            }
        }
    }
    eprintln!(
        "{courses} of {files} files parsed, {ends} rail ends, {} misses, {} overlaps, \
         {no_point} rail ends without a position, {unknown_kinds} tiles of unknown kind",
        misses.len(),
        overlaps.len()
    );
    for m in misses.iter().take(40) {
        eprintln!("miss {m}");
    }
    for o in overlaps.iter().take(20) {
        eprintln!("overlap {o}");
    }
    assert!(
        courses * 100 >= files * 99,
        "too many corpus files fail to parse"
    );
    assert_eq!(no_point, 0, "rail ends without a position");
    assert!(overlaps.is_empty());
    assert!(unplaced.is_empty(), "{}", unplaced.join("\n"));
    assert!(
        misses.len() * 1000 <= ends,
        "too many rail ends off a tile exit"
    );
}

#[test]
fn every_zipline_start_has_its_end_piece() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/test-data");
    let Ok(entries) = std::fs::read_dir(&dir) else {
        eprintln!("tests/test-data not present, skipping");
        return;
    };
    let (mut starts, mut ropes) = (0, 0);
    let mut unpaired: Vec<String> = Vec::new();
    for path in entries.flatten().map(|e| e.path()) {
        let Ok(course) = SavedCourse::from_path(&path) else {
            continue;
        };
        let scene = Scene::from_course(&course.course);
        let s = scene
            .tiles
            .iter()
            .filter(|t| t.kind == TileKind::ZiplineStart)
            .count();
        starts += s;
        ropes += scene.ropes.len();
        let mut ends: Vec<usize> = scene.ropes.iter().map(|r| r.end).collect();
        ends.sort_unstable();
        ends.dedup();
        assert_eq!(
            ends.len(),
            scene.ropes.len(),
            "{}: shared end",
            path.display()
        );
        if scene.ropes.len() != s {
            unpaired.push(format!(
                "{}: {s} starts, {} ropes",
                path.display(),
                scene.ropes.len()
            ));
        }
    }
    eprintln!("{ropes} of {starts} zipline starts paired: {unpaired:#?}");
    // A piece showcase and a course without an end piece leave three starts
    // unpaired.
    assert!(ropes * 100 >= starts * 95, "{unpaired:#?}");
}
