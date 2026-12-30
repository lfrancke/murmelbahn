//! Dump the GraviSheet CSV row for every course in a directory, prefixed by the
//! course code (the file stem). Used to re-validate our output against the
//! GraviSheet xlsx via the gsdiff harness.
//!
//! Usage: dump_gravisheet_csv [dir]   (default: lib/tests/test-data)

use murmelbahn_lib::app::BillOfMaterials;
use murmelbahn_lib::app::course::SavedCourse;
use murmelbahn_lib::gravisheet::GraviSheetOutput;
use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    let dir = env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("lib/tests/test-data"));

    let mut entries: Vec<_> = fs::read_dir(&dir)
        .expect("read dir")
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().map(|e| e == "course").unwrap_or(false))
        .collect();
    entries.sort();

    for path in entries {
        let code = path.file_stem().unwrap().to_string_lossy().to_uppercase();
        let Ok(bytes) = fs::read(&path) else { continue };
        let Ok(course) = SavedCourse::from_bytes(&bytes) else {
            continue;
        };
        let bom = BillOfMaterials::from(course.course);
        let gso = GraviSheetOutput::from(bom);

        let mut wtr = csv::WriterBuilder::new()
            .has_headers(false)
            .from_writer(vec![]);
        wtr.serialize(&gso).expect("serialize gso");
        let line = String::from_utf8(wtr.into_inner().expect("into inner")).expect("utf8");
        print!("{code},{line}");
    }
}
