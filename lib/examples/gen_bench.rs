//! Runs the generator over many seeds: pieces per course, time per request
//! and how often a course comes out.
//!
//!   cargo run --release -p murmelbahn-lib --example gen_bench -- --seeds 50
//!   (optional: --stocks starter,starter_xxl --sizes small,large)

use murmelbahn_lib::app::layer::TileKind;
use murmelbahn_lib::generate::catalogue::Catalogue;
use murmelbahn_lib::generate::flow::{Board, routes};
use murmelbahn_lib::generate::{GeneratedCourse, Settings, generate};
use murmelbahn_lib::physical::{BillOfMaterials, Element, Inventory, SetRepo};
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

/// Tile target per size, as the web API uses it.
fn target(size: &str) -> usize {
    match size {
        "small" => 15,
        "medium" => 35,
        "large" => 70,
        "xl" => 140,
        _ => 220,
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

/// Footprint of a course: (base plates with a tile, occupied cells, tiles per
/// occupied cell, share of cells holding several tiles, share of tiles on
/// clear layers, share of base plates' cells with a tile or rail crossing).
type Footprint = (usize, usize, f64, f64, f64, f64);

fn footprint(c: &GeneratedCourse) -> Footprint {
    let p = &c.plan;
    let centre = |q: (i32, i32)| (q.0 + 2, q.1 - 3);
    let dist = |a: (i32, i32), b: (i32, i32)| {
        let (dq, dr) = (a.0 - b.0, a.1 - b.1);
        (dq.abs() + dr.abs() + (dq + dr).abs()) / 2
    };
    let mut cells: HashMap<(i32, i32), usize> = HashMap::new();
    for t in &p.tiles {
        *cells.entry(t.cell).or_insert(0) += 1;
    }
    let plates: HashSet<(i32, i32)> = cells
        .keys()
        .filter_map(|c| {
            p.plates
                .iter()
                .copied()
                .min_by_key(|q| (dist(centre(*q), *c), *q))
        })
        .collect();
    let stacked = cells.values().filter(|n| **n > 1).count();
    let on_layer = p.tiles.iter().filter(|t| t.layer.is_some()).count();
    let n = p.tiles.len().max(1) as f64;
    let mut covered: HashSet<(i32, i32)> = cells.keys().copied().collect();
    for r in &p.rails {
        let (a, b) = (r.from.0, r.to.0);
        let steps = dist(a, b).max(1);
        for i in 1..steps {
            covered.insert((a.0 + (b.0 - a.0) * i / steps, a.1 + (b.1 - a.1) * i / steps));
        }
    }
    (
        plates.len(),
        cells.len(),
        n / cells.len().max(1) as f64,
        stacked as f64 / cells.len().max(1) as f64,
        on_layer as f64 / n,
        covered.len() as f64 / (27 * plates.len().max(1)) as f64,
    )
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

/// How a course's marbles lose height: the longest run of tiles on one level
/// any finishing marble passes, the share of rails without a drop, the share
/// of the stock's height it uses, and the shortest way of a starter's marble
/// as a share of the longest.
fn slope(c: &GeneratedCourse, stock: &BillOfMaterials) -> (usize, f64, f64, f64) {
    let p = &c.plan;
    let board = Board::from_course(&c.course.course);
    let runs = routes(&board, Catalogue::shared());
    let mut longest = 0;
    let mut ways = Vec::new();
    for (_, run) in &runs {
        if run.released_by.is_none() {
            ways.push(run.steps.len());
        }
        let mut level = 0;
        let mut previous = None;
        for step in &run.steps {
            let height = board.tiles[step.tile].height;
            level = if previous == Some(height) {
                level + 1
            } else {
                1
            };
            previous = Some(height);
            longest = longest.max(level);
        }
    }
    let flat = p
        .rails
        .iter()
        .filter(|r| p.tiles[r.from_tile].height == p.tiles[r.to_tile].height)
        .count();
    let units = |of: &HashMap<Element, i32>| {
        let n = |e: Element| of.get(&e).copied().unwrap_or(0);
        2 * n(Element::Stacker)
            + n(Element::StackerSmall)
            + 14 * (n(Element::StackerTowerClosed) + n(Element::StackerTowerOpened))
    };
    let balance = ways.iter().min().copied().unwrap_or(0) as f64
        / ways.iter().max().copied().unwrap_or(1).max(1) as f64;
    (
        longest,
        flat as f64 / p.rails.len().max(1) as f64,
        units(&p.elements) as f64 / units(&stock.elements).max(1) as f64,
        balance,
    )
}

fn main() {
    let seeds: u64 = arg("--seeds", "20").parse().unwrap();
    let stocks = arg(
        "--stocks",
        "starter,starter_xxl,pro_starter_giant+starter_xxl",
    );
    let sizes = arg("--sizes", "small,medium,large,xl");
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut repo = SetRepo::new();
    repo.read_directory(root.join("data/sets")).unwrap();
    println!(
        "| stock | size | ok | tiles median | tiles max | pieces median | level run median | level run max | level rails | height used | balance | ms median | ms p95 | top median | layers | kinds | rail links | trigram repeats | pairwise distance | top-3 distance | plates | cells | tiles/cell | stacked | on layer | plate fill | marbles | low | lifts | spectacle |"
    );
    println!(
        "|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|"
    );
    for stock_name in stocks.split(',') {
        let inventory = Inventory {
            sets: stock_name.split('+').map(|s| (s.to_string(), 1)).collect(),
            extra_elements: HashMap::new(),
        };
        let stock = BillOfMaterials::from_inventory(&inventory, &repo).expect("known sets");
        for size in sizes.split(',') {
            let mut times = Vec::new();
            let mut tiles = Vec::new();
            let mut pieces = Vec::new();
            let mut best: Vec<GeneratedCourse> = Vec::new();
            let mut within: Vec<f64> = Vec::new();
            for seed in 0..seeds {
                let t = Instant::now();
                let result = generate(&stock, &[], seed, Settings::for_target(target(size)), None);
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
                    let top: Vec<HashSet<String>> = g.courses.iter().take(3).map(bigrams).collect();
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
            let mean = |f: &dyn Fn(&GeneratedCourse) -> f64| best.iter().map(f).sum::<f64>() / n;
            let slopes: Vec<_> = best.iter().map(|c| slope(c, &stock)).collect();
            let mut levels: Vec<usize> = slopes.iter().map(|s| s.0).collect();
            levels.sort_unstable();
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
            let prints: Vec<_> = best.iter().map(footprint).collect();
            let fmean = |f: &dyn Fn(&Footprint) -> f64| {
                prints.iter().map(f).sum::<f64>() / prints.len().max(1) as f64
            };
            let marbles = mean(&|c| c.marbles.len() as f64);
            let low = mean(&|c| {
                let low = c.plan.tiles.iter().filter(|t| t.height < 3).count();
                low as f64 / c.plan.tiles.len().max(1) as f64
            });
            let count = |kinds: &[TileKind]| {
                mean(&|c| {
                    c.plan
                        .tiles
                        .iter()
                        .filter(|t| kinds.contains(&t.kind))
                        .count() as f64
                })
            };
            let lifts = count(&[
                TileKind::Cascade,
                TileKind::Lever,
                TileKind::Elevator,
                TileKind::Flip,
                TileKind::Transfer,
            ]);
            let spectacle = count(&[TileKind::Splash, TileKind::Cannon, TileKind::Trampolin0]);
            println!(
                "| {stock_name} | {size} | {}/{seeds} | {} | {} | {} | {} | {} | {:.2} | {:.2} | {:.2} | {:.0} | {:.0} | {} | {layers:.1} | {kinds:.1} | {rail_links:.2} | {trigram:.2} | {distance:.2} | {:.2} | {:.1} | {:.0} | {:.2} | {:.2} | {:.2} | {:.2} | {marbles:.1} | {low:.2} | {lifts:.1} | {spectacle:.1} |",
                tiles.len(),
                med(&tiles),
                tiles.last().copied().unwrap_or(0),
                med(&pieces),
                med(&levels),
                levels.last().copied().unwrap_or(0),
                slopes.iter().map(|s| s.1).sum::<f64>() / n,
                slopes.iter().map(|s| s.2).sum::<f64>() / n,
                slopes.iter().map(|s| s.3).sum::<f64>() / n,
                times[times.len() / 2],
                times[(times.len() * 95 / 100).min(times.len() - 1)],
                med(&tops),
                within.iter().sum::<f64>() / within.len().max(1) as f64,
                fmean(&|f| f.0 as f64),
                fmean(&|f| f.1 as f64),
                fmean(&|f| f.2),
                fmean(&|f| f.3),
                fmean(&|f| f.4),
                fmean(&|f| f.5),
            );
        }
    }
}
