//! Writes the link preview and the list picture of a course file.
//!
//! Usage: `cargo run --release -p murmelbahn-lib --example picture FILE OUT_DIR`

use murmelbahn_lib::app::course::SavedCourse;
use murmelbahn_lib::app::picture::{Caption, picture};
use murmelbahn_lib::app::scene::Scene;
use murmelbahn_lib::generate::catalogue::Catalogue;
use murmelbahn_lib::generate::flow::{Board, routes};
use std::path::PathBuf;
use std::time::Instant;

fn main() {
    let mut args = std::env::args().skip(1).map(PathBuf::from);
    let (file, out) = (args.next().expect("FILE"), args.next().expect("OUT_DIR"));
    let code = file.file_stem().expect("a file").to_string_lossy();
    let course = SavedCourse::from_path(&file).expect("a course");
    let title = course.course.meta_data().title;
    let scene = Scene::from_course(&course.course);
    let runs = routes(&Board::from_scene(&scene), Catalogue::shared());
    let lines = [format!("{} tiles", scene.tiles.len()), code.to_string()];
    for (name, size, caption) in [
        (
            "preview",
            (1200, 630),
            Some(Caption {
                title: if title.trim().is_empty() {
                    &code
                } else {
                    &title
                },
                lines: &lines,
            }),
        ),
        ("card", (480, 300), None),
    ] {
        let start = Instant::now();
        let png = picture(&scene, &runs, size, caption).expect("a picture");
        println!(
            "{code} {name}: {} KB in {:?}",
            png.len() / 1024,
            start.elapsed()
        );
        std::fs::write(out.join(format!("{code}-{name}.png")), png).expect("written");
    }
}
