//! Generates courses for a set of GraviTrax sets.
//!
//!   cargo run -p murmelbahn-lib --example generate -- --sets starter --count 12 --out DIR
//!   (optional: --require Cross,SwitchLeft, --engine 6 with --target as v6's tile target)
//!
//! Each course is written as `NN.course` (the app's save format) and `NN.json`
//! (layout, marble paths and parts, for viewers), plus `index.json`.

use murmelbahn_lib::generate::{generate_all, v6};
use murmelbahn_lib::physical::{BillOfMaterials, Inventory, SetRepo};
use serde_json::json;
use std::collections::HashMap;
use std::path::PathBuf;

fn arg(name: &str, default: &str) -> String {
    let args: Vec<String> = std::env::args().collect();
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1).cloned())
        .unwrap_or_else(|| default.to_string())
}

fn main() {
    let sets = arg("--sets", "starter");
    let count: usize = arg("--count", "12").parse().unwrap();
    let attempts: u64 = arg("--attempts", "20000").parse().unwrap();
    let seed: u64 = arg("--seed", "1").parse().unwrap();
    let target: usize = arg("--target", "14").parse().unwrap();
    let out = PathBuf::from(arg("--out", "generated"));
    std::fs::create_dir_all(&out).unwrap();

    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut repo = SetRepo::new();
    repo.read_directory(root.join("data/sets")).unwrap();
    let inventory = Inventory {
        sets: sets.split(',').map(|s| (s.to_string(), 1)).collect(),
        extra_elements: HashMap::new(),
    };
    let owned = BillOfMaterials::from_inventory(&inventory, &repo).expect("known sets");
    // Comma-separated tile kinds that every course must contain, e.g. Cross,SwitchLeft.
    let required: Vec<murmelbahn_lib::app::layer::TileKind> = arg("--require", "")
        .split(',')
        .filter(|s| !s.is_empty())
        .map(|s| serde_json::from_value(json!(s)).expect("known tile kind"))
        .collect();
    let generation = if arg("--engine", "5") == "6" {
        v6::generate(
            &owned,
            &required,
            seed,
            v6::Settings::for_target(target),
            None,
        )
    } else {
        generate_all(&owned, &required, seed, attempts, target)
    }
    .expect("can generate");
    eprintln!(
        "attempts {attempts}, complete layouts {}, passed all checks {}, rejected {:?}",
        generation.complete,
        generation.courses.len(),
        generation.rejected
    );
    for kind in ["Cascade", "Cannon", "Splash", "Drop"] {
        let with = generation
            .courses
            .iter()
            .filter(|c| c.plan.tiles.iter().any(|t| format!("{:?}", t.kind) == kind))
            .count();
        if with > 0 {
            eprintln!("  {with} courses with a {kind}");
        }
    }
    let towers = generation
        .courses
        .iter()
        .filter(|c| c.plan.tiles.iter().any(|t| t.tower.is_some()))
        .count();
    let highest = generation
        .courses
        .iter()
        .flat_map(|c| c.plan.tiles.iter().map(|t| t.height))
        .max()
        .unwrap_or(0);
    eprintln!("  {towers} courses with a tower, highest tile {highest} small stackers up");
    let layered = generation
        .courses
        .iter()
        .filter(|c| !c.plan.layers.is_empty())
        .count();
    eprintln!("  {layered} courses with a clear layer");

    let mut index = Vec::new();
    for (n, course) in generation.courses.iter().take(count).enumerate() {
        let plan = &course.plan;
        let name = format!("{:02}", n + 1);
        std::fs::write(out.join(format!("{name}.course")), &course.bytes).unwrap();
        let doc = json!({
            "name": name, "seed": course.seed, "sets": sets, "score": plan.score,
            "plates": plan.plates, "tiles": plan.tiles, "rails": plan.rails,
            "elements": plan.elements, "marbles": course.marbles,
        });
        std::fs::write(
            out.join(format!("{name}.json")),
            serde_json::to_string_pretty(&doc).unwrap(),
        )
        .unwrap();
        index.push(json!({"name": name, "score": plan.score, "tiles": plan.tiles.len(), "rails": plan.rails.len(),
            "start_height": plan.tiles[0].height}));
    }
    std::fs::write(
        out.join("index.json"),
        serde_json::to_string_pretty(&json!({"sets": sets, "courses": index})).unwrap(),
    )
    .unwrap();
    eprintln!("wrote {} courses to {}", index.len(), out.display());
}
