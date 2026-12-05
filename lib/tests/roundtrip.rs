//! Every SkyTrax course in the corpus serialises back to its original bytes.
//! The fixtures are local-only, so the test skips when they are absent.

use murmelbahn_lib::app::course::{Course, SavedCourse};
use murmelbahn_lib::app::write::skytrax_course_bytes;
use std::path::PathBuf;

#[test]
fn skytrax_courses_round_trip_byte_for_byte() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/test-data");
    let Ok(entries) = std::fs::read_dir(&dir) else {
        eprintln!("tests/test-data not present, skipping");
        return;
    };
    let (mut checked, mut failures) = (0, Vec::new());
    for entry in entries.flatten() {
        let bytes = std::fs::read(entry.path()).unwrap();
        let Ok(saved) = SavedCourse::from_bytes(&bytes) else {
            continue;
        };
        let Course::SkyTrax(course) = &saved.course else {
            continue;
        };
        checked += 1;
        match skytrax_course_bytes(&saved.header, course) {
            Ok(out) if out == bytes => {}
            Ok(out) => {
                let first_diff = out.iter().zip(&bytes).position(|(a, b)| a != b);
                failures.push(format!(
                    "{}: {} vs {} bytes, first difference at {:?}",
                    entry.file_name().to_string_lossy(),
                    out.len(),
                    bytes.len(),
                    first_diff
                ));
            }
            Err(e) => failures.push(format!("{}: {e}", entry.file_name().to_string_lossy())),
        }
    }
    eprintln!("checked {checked} SkyTrax courses");
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
