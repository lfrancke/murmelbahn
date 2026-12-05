//! Garbled course files never panic the parser, the bill of materials, the
//! scene or the flow model. Corpus courses get a few bytes overwritten at
//! pseudo-random positions; whatever still parses must count and place
//! without a panic. The fixtures are local-only, so the test skips when they
//! are absent.

use murmelbahn_lib::app::BillOfMaterials;
use murmelbahn_lib::app::course::SavedCourse;
use murmelbahn_lib::app::scene::Scene;
use murmelbahn_lib::generate::catalogue::Catalogue;
use murmelbahn_lib::generate::flow::{Board, routes};
use murmelbahn_lib::physical::BillOfMaterials as PhysicalBillOfMaterials;
use std::path::PathBuf;

const COURSES: usize = 60;
const MUTATIONS_PER_COURSE: u64 = 25;

fn next(state: &mut u64) -> u64 {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    *state
}

#[test]
fn garbled_courses_do_not_panic() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/test-data");
    let Ok(entries) = std::fs::read_dir(&dir) else {
        eprintln!("tests/test-data not present, skipping");
        return;
    };
    let mut paths: Vec<_> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "course"))
        .collect();
    paths.sort();
    let mut state = 0x9e37_79b9_7f4a_7c15_u64;
    let (mut parsed, mut tried) = (0, 0);
    let mut panics = Vec::new();
    for path in paths.iter().take(COURSES) {
        let original = std::fs::read(path).expect("fixture reads");
        for _ in 0..MUTATIONS_PER_COURSE {
            let mut bytes = original.clone();
            // Leave the header alone sometimes, so mutations reach the body.
            for _ in 0..(1 + next(&mut state) % 4) {
                let at = (next(&mut state) as usize) % bytes.len();
                bytes[at] = next(&mut state) as u8;
            }
            tried += 1;
            let result = std::panic::catch_unwind(|| {
                let Ok(course) = SavedCourse::from_bytes(&bytes) else {
                    return false;
                };
                let scene = Scene::from_course(&course.course);
                let _ = routes(&Board::from_scene(&scene), Catalogue::shared());
                let _ = PhysicalBillOfMaterials::try_from(BillOfMaterials::from(course.course));
                true
            });
            match result {
                Ok(true) => parsed += 1,
                Ok(false) => {}
                Err(_) => panics.push(path.file_name().unwrap().to_string_lossy().into_owned()),
            }
        }
    }
    eprintln!(
        "{tried} garbled courses, {parsed} still parse, {} panicked",
        panics.len()
    );
    assert!(panics.is_empty(), "panicked on: {}", panics.join(", "));
}
