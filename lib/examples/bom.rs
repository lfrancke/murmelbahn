//! Prints the bill of materials JSON that `GET /api/course/{code}/bom` serves,
//! for a local course file.
//!
//! Usage: `cargo run -p murmelbahn-lib --example bom -- FILE.course`

use murmelbahn_lib::app::BillOfMaterials;
use murmelbahn_lib::app::course::SavedCourse;

fn main() {
    let path = std::env::args().nth(1).expect("course file");
    let course = SavedCourse::from_path(&path).expect("course parses").course;
    let bom = BillOfMaterials::from(course);
    println!("{}", serde_json::to_string(&bom).expect("serialises"));
}
