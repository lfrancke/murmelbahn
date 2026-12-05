//! Compares the v5 and v6 generators over many seeds: pieces per course,
//! time per request and how often a course comes out.
//!
//!   cargo run --release -p murmelbahn-lib --example gen_bench -- --seeds 50
//!   (optional: --engine 5|6 --stocks starter,starter_xxl --sizes small,large)

use murmelbahn_lib::generate::{generate_all, v6};
use murmelbahn_lib::physical::{BillOfMaterials, Inventory, SetRepo};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Instant;

fn arg(name: &str, default: &str) -> String {
    let args: Vec<String> = std::env::args().collect();
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1).cloned())
        .unwrap_or_else(|| default.to_string())
}

/// v5 tiles and attempts per size, as the web API uses them, and the v6
/// target.
fn plan(size: &str) -> (usize, u64, usize) {
    match size {
        "small" => (8, 3000, 15),
        "medium" => (12, 3000, 35),
        "large" => (18, 3000, 70),
        _ => (18, 3000, 140),
    }
}

fn main() {
    let seeds: u64 = arg("--seeds", "20").parse().unwrap();
    let engines: Vec<String> = arg("--engine", "5,6")
        .split(',')
        .map(String::from)
        .collect();
    let stocks = arg(
        "--stocks",
        "starter,starter_xxl,pro_starter_giant+starter_xxl",
    );
    let sizes = arg("--sizes", "small,medium,large,xl");
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut repo = SetRepo::new();
    repo.read_directory(root.join("data/sets")).unwrap();
    println!(
        "| stock | size | engine | ok | tiles median | tiles max | pieces median | ms median | ms p95 |"
    );
    println!("|---|---|---|---|---|---|---|---|---|");
    for stock_name in stocks.split(',') {
        let inventory = Inventory {
            sets: stock_name.split('+').map(|s| (s.to_string(), 1)).collect(),
            extra_elements: HashMap::new(),
        };
        let stock = BillOfMaterials::from_inventory(&inventory, &repo).expect("known sets");
        for size in sizes.split(',') {
            let (v5_tiles, attempts, v6_tiles) = plan(size);
            for engine in &engines {
                let mut times = Vec::new();
                let mut tiles = Vec::new();
                let mut pieces = Vec::new();
                for seed in 0..seeds {
                    let t = Instant::now();
                    let result = if engine == "5" {
                        generate_all(&stock, &[], seed, attempts, v5_tiles)
                    } else {
                        v6::generate(&stock, &[], seed, v6::Settings::for_target(v6_tiles), None)
                    };
                    times.push(t.elapsed().as_secs_f64() * 1000.0);
                    if std::env::var_os("BENCH_SEEDS").is_some() {
                        match &result {
                            Ok(g) => eprintln!(
                                "  seed {seed}: {} tiles, {} found, {} complete, rejected {:?}",
                                g.courses.first().map_or(0, |c| c.plan.tiles.len()),
                                g.courses.len(),
                                g.complete,
                                g.rejected
                            ),
                            Err(e) => eprintln!("  seed {seed}: {e}"),
                        }
                    }
                    if let Ok(g) = result {
                        if let Some(c) = g.courses.first() {
                            tiles.push(c.plan.tiles.len());
                            pieces.push(c.plan.tiles.len() + c.plan.rails.len());
                        }
                    }
                }
                times.sort_by(f64::total_cmp);
                tiles.sort_unstable();
                pieces.sort_unstable();
                let med = |v: &[usize]| v.get(v.len() / 2).copied().unwrap_or(0);
                println!(
                    "| {stock_name} | {size} | v{engine} | {}/{seeds} | {} | {} | {} | {:.0} | {:.0} |",
                    tiles.len(),
                    med(&tiles),
                    tiles.last().copied().unwrap_or(0),
                    med(&pieces),
                    times[times.len() / 2],
                    times[(times.len() * 95 / 100).min(times.len() - 1)],
                );
            }
        }
    }
}
