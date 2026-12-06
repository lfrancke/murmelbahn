//! Compares the v5 and v6 generators over many seeds: pieces per course,
//! time per request and how often a course comes out.
//!
//!   cargo run --release -p murmelbahn-lib --example gen_bench -- --seeds 50
//!   (optional: --engine 5|6 --stocks starter,starter_xxl --sizes small,large)

use murmelbahn_lib::generate::{GeneratedCourse, generate_all, v6};
use murmelbahn_lib::physical::{BillOfMaterials, Inventory, SetRepo};
use std::collections::{HashMap, HashSet};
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
        "xl" => (18, 3000, 140),
        _ => (18, 3000, 220),
    }
}

/// Consecutive placed tiles as (kind, kind, height step), the unit the
/// variety numbers compare courses by.
fn bigrams(c: &GeneratedCourse) -> HashSet<String> {
    c.plan
        .tiles
        .windows(2)
        .map(|w| {
            format!(
                "{:?}>{:?}{}",
                w[0].kind,
                w[1].kind,
                (w[1].height - w[0].height).clamp(-9, 9)
            )
        })
        .collect()
}

/// Share of a course's kind trigrams that repeat an earlier one.
fn repeats(c: &GeneratedCourse) -> f64 {
    let kinds: Vec<String> = c
        .plan
        .tiles
        .iter()
        .map(|t| format!("{:?}", t.kind))
        .collect();
    let grams: Vec<String> = kinds.windows(3).map(|w| w.join(">")).collect();
    let distinct: HashSet<&String> = grams.iter().collect();
    if grams.is_empty() {
        return 0.0;
    }
    1.0 - distinct.len() as f64 / grams.len() as f64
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
        "| stock | size | engine | ok | tiles median | tiles max | pieces median | ms median | ms p95 | top median | layers | kinds | rail links | trigram repeats | pairwise distance | top-3 distance |"
    );
    println!("|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|");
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
                let mut best: Vec<GeneratedCourse> = Vec::new();
                let mut within: Vec<f64> = Vec::new();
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
                        let top: Vec<HashSet<String>> =
                            g.courses.iter().take(3).map(bigrams).collect();
                        for i in 0..top.len() {
                            for j in i + 1..top.len() {
                                let inter = top[i].intersection(&top[j]).count() as f64;
                                let union = top[i].union(&top[j]).count().max(1) as f64;
                                within.push(1.0 - inter / union);
                            }
                        }
                        if let Some(c) = g.courses.into_iter().next() {
                            tiles.push(c.plan.tiles.len());
                            pieces.push(c.plan.tiles.len() + c.plan.rails.len());
                            best.push(c);
                        }
                    }
                }
                times.sort_by(f64::total_cmp);
                tiles.sort_unstable();
                pieces.sort_unstable();
                let med = |v: &[usize]| v.get(v.len() / 2).copied().unwrap_or(0);
                let mut tops: Vec<usize> = best
                    .iter()
                    .map(|c| c.plan.tiles.iter().map(|t| t.height).max().unwrap_or(0) as usize)
                    .collect();
                tops.sort_unstable();
                let n = best.len().max(1) as f64;
                let mean =
                    |f: &dyn Fn(&GeneratedCourse) -> f64| best.iter().map(f).sum::<f64>() / n;
                let layers = mean(&|c| c.plan.layers.len() as f64);
                let kinds = mean(&|c| {
                    c.plan
                        .tiles
                        .iter()
                        .map(|t| format!("{:?}", t.kind))
                        .collect::<HashSet<_>>()
                        .len() as f64
                });
                let rail_links =
                    mean(&|c| c.plan.rails.len() as f64 / (c.plan.tiles.len().max(2) - 1) as f64);
                let trigram = mean(&repeats);
                let grams: Vec<HashSet<String>> = best.iter().map(bigrams).collect();
                let (mut sum, mut pairs) = (0.0, 0);
                for i in 0..grams.len() {
                    for j in i + 1..grams.len() {
                        let inter = grams[i].intersection(&grams[j]).count() as f64;
                        let union = grams[i].union(&grams[j]).count().max(1) as f64;
                        sum += 1.0 - inter / union;
                        pairs += 1;
                    }
                }
                let distance = if pairs > 0 { sum / pairs as f64 } else { 0.0 };
                println!(
                    "| {stock_name} | {size} | v{engine} | {}/{seeds} | {} | {} | {} | {:.0} | {:.0} | {} | {layers:.1} | {kinds:.1} | {rail_links:.2} | {trigram:.2} | {distance:.2} | {:.2} |",
                    tiles.len(),
                    med(&tiles),
                    tiles.last().copied().unwrap_or(0),
                    med(&pieces),
                    times[times.len() / 2],
                    times[(times.len() * 95 / 100).min(times.len() - 1)],
                    med(&tops),
                    within.iter().sum::<f64>() / within.len().max(1) as f64,
                );
            }
        }
    }
}
