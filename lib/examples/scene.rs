//! Writes the scene JSON that `GET /api/course/{code}/scene` serves, for a
//! local course file.
//!
//! Usage: `cargo run -p murmelbahn-lib --example scene -- FILE.course > scene.json`

use murmelbahn_lib::app::course::SavedCourse;
use murmelbahn_lib::app::scene::Scene;
use murmelbahn_lib::generate::catalogue::Catalogue;
use murmelbahn_lib::generate::flow::{Board, routes};
use serde_json::json;

fn main() {
    let path = std::env::args().nth(1).expect("course file");
    let course = SavedCourse::from_path(&path).expect("course parses").course;
    let scene = Scene::from_course(&course);
    let marbles: Vec<_> = routes(&Board::from_scene(&scene), Catalogue::shared())
        .into_iter()
        .map(|(start, run)| json!({"start": start, "run": run}))
        .collect();
    let code = std::path::Path::new(&path)
        .file_stem()
        .map(|s| s.to_string_lossy().to_uppercase())
        .unwrap_or_default();
    let out = json!({
        "code": code,
        "title": course.meta_data().title,
        "scene": scene,
        "marbles": marbles,
    });
    println!("{}", serde_json::to_string(&out).expect("serialises"));
}
