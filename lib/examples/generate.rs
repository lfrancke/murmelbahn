//! Generates courses for a set of GraviTrax sets.
//!
//!   cargo run -p murmelbahn-lib --example generate -- --sets starter --count 12 --out DIR
//!
//! Each course is written as `NN.course` (the app's save format) and `NN.json`
//! (layout, marble paths and parts, for viewers), plus `index.json`.

use murmelbahn_lib::app::BillOfMaterials as AppBom;
use murmelbahn_lib::app::course::SavedCourse;
use murmelbahn_lib::app::write::skytrax_course_bytes;
use murmelbahn_lib::generate::build::{Plan, build_one, to_course};
use murmelbahn_lib::generate::catalogue::{Catalogue, Port};
use murmelbahn_lib::generate::flow::{Board, Outcome, roll};
use murmelbahn_lib::physical::{BillOfMaterials, Inventory, SetRepo};
use serde_json::json;
use std::collections::{HashMap, HashSet};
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
    let cat = Catalogue::load();

    let (mut built, mut valid, mut rejected) = (0, Vec::new(), HashMap::<String, usize>::new());
    let mut seen = HashSet::new();
    for attempt in 0..attempts {
        let s = seed.wrapping_mul(1_000_003).wrapping_add(attempt);
        let Some(plan) = build_one(&cat, &owned.elements, s, target + (attempt as usize % 8))
        else {
            continue;
        };
        built += 1;
        match check(&plan, &cat, &owned) {
            Ok((bytes, marbles)) => {
                let key: Vec<_> = plan
                    .tiles
                    .iter()
                    .map(|t| (t.cell, format!("{:?}", t.kind), t.rotation, t.height))
                    .collect();
                if seen.insert(format!("{key:?}")) {
                    valid.push((plan, bytes, marbles, s));
                }
            }
            Err(why) => *rejected.entry(why).or_default() += 1,
        }
    }
    valid.sort_by_key(|v| std::cmp::Reverse(v.0.score));
    eprintln!(
        "attempts {attempts}, complete layouts {built}, passed all checks {}, rejected {rejected:?}",
        valid.len()
    );

    let mut index = Vec::new();
    for (n, (plan, bytes, marbles, s)) in valid.iter().take(count).enumerate() {
        let name = format!("{:02}", n + 1);
        std::fs::write(out.join(format!("{name}.course")), bytes).unwrap();
        let doc = json!({
            "name": name, "seed": s, "sets": sets, "score": plan.score,
            "plates": plan.plates, "tiles": plan.tiles, "rails": plan.rails,
            "elements": plan.elements, "marbles": marbles,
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

type Marbles = Vec<Vec<serde_json::Value>>;

/// Serialises the plan, reads it back and checks parts and marble paths.
fn check(
    plan: &Plan,
    cat: &Catalogue,
    owned: &BillOfMaterials,
) -> Result<(Vec<u8>, Marbles), String> {
    let (header, course) = to_course(plan, cat);
    let bytes = skytrax_course_bytes(&header, &course).map_err(|e| format!("write: {e}"))?;
    let parsed = SavedCourse::from_bytes(&bytes).map_err(|_| "reparse".to_string())?;

    let app_bom = AppBom::from(SavedCourse::from_bytes(&bytes).unwrap().course);
    let needed = BillOfMaterials::try_from(app_bom).map_err(|_| "unmapped element".to_string())?;
    if owned.subtract(&needed).any_missing() {
        return Err("needs parts not owned".into());
    }

    let board = Board::from_course(&parsed.course);
    let starter = board
        .tiles
        .iter()
        .position(|t| cat.get(&t.kind).is_some_and(|s| s.is_start()))
        .ok_or("no starter")?;
    let switches = board
        .tiles
        .iter()
        .filter(|t| format!("{:?}", t.kind).starts_with("Switch"))
        .count();
    let choices = cat
        .get(&board.tiles[starter].kind)
        .unwrap()
        .next(Port::Outside, 0)
        .len();
    for choice in 0..choices {
        let mut states = HashMap::new();
        let runs: Vec<_> = (0..=switches)
            .map(|_| roll(&board, cat, starter, choice, &mut states))
            .collect();
        if runs.iter().all(|r| r.outcome == Outcome::Finished) {
            let marbles = runs
                .iter()
                .map(|r| r.steps.iter().map(|s| json!({"cell": board.tiles[s.tile].cell, "entered": s.entered, "left": s.left})).collect())
                .collect();
            return Ok((bytes, marbles));
        }
    }
    Err("a marble does not reach a finish".into())
}
