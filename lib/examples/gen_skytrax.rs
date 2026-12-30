//! How much SkyTrax the generated courses use, per box.
//!
//!   cargo run --release -p murmelbahn-lib --example gen_skytrax [-- OUT_DIR]
//!
//! For each box: courses found, SkyTrax pieces and rails per course, length
//! and time. Then every SkyTrax kind required once per seed. The first course
//! of every seed goes to OUT_DIR.

use murmelbahn_lib::generate::build::placeable_kinds;
use murmelbahn_lib::generate::{Settings, generate};
use murmelbahn_lib::physical::{BillOfMaterials, Inventory, SetRepo};
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::time::Instant;

const SEEDS: u64 = 12;

fn stock(repo: &SetRepo, sets: &[&str]) -> BillOfMaterials {
    let inventory = Inventory {
        sets: sets.iter().map(|s| (s.to_string(), 1)).collect(),
        extra_elements: HashMap::new(),
    };
    BillOfMaterials::from_inventory(&inventory, repo).expect("known sets")
}

fn median<T: PartialOrd + Copy + Default>(mut v: Vec<T>) -> T {
    v.sort_by(|a, b| a.partial_cmp(b).expect("no NaN"));
    v.get(v.len() / 2).copied().unwrap_or_default()
}

fn main() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut repo = SetRepo::new();
    repo.read_directory(root.join("data/sets"))
        .expect("set files");
    let out = std::env::args().nth(1).map(PathBuf::from);
    if let Some(dir) = &out {
        std::fs::create_dir_all(dir).expect("output directory");
    }
    let boxes: [&[&str]; 4] = [
        &["starter", "ext_skytrax"],
        &["starter_xxl", "ext_skytrax"],
        &["action_m_skytrax"],
        &["action_xxl_skytrax"],
    ];
    println!(
        "box target found with-kst with-spiral kst-tiles(med) kst-rails(med) tiles(med) pieces(med) ms(med) ms(max)"
    );
    for sets in boxes {
        let owned = stock(&repo, sets);
        for target in [15, 35, 60, 200] {
            let (mut found, mut with, mut spiral) = (0, 0, 0);
            let (mut kst, mut slides, mut tiles, mut pieces, mut ms) =
                (vec![], vec![], vec![], vec![], vec![]);
            let mut used: BTreeMap<String, usize> = BTreeMap::new();
            for seed in 1..=SEEDS {
                let t = Instant::now();
                let made = generate(&owned, &[], seed, Settings::for_target(target), None);
                ms.push(t.elapsed().as_millis() as u64);
                let Some(c) = made.ok().and_then(|g| g.courses.into_iter().next()) else {
                    continue;
                };
                found += 1;
                let kinds: Vec<String> = c
                    .plan
                    .tiles
                    .iter()
                    .map(|t| format!("{:?}", t.kind))
                    .collect();
                let n = kinds.iter().filter(|k| k.starts_with("Kst")).count();
                let rails: Vec<_> = c
                    .plan
                    .rails
                    .iter()
                    .filter(|r| r.length.starts_with("Kst"))
                    .map(|r| r.length.clone())
                    .collect();
                with += usize::from(n > 0);
                spiral += usize::from(kinds.iter().any(|k| k.starts_with("KstSpiral")));
                kst.push(n);
                slides.push(rails.len());
                tiles.push(kinds.len());
                pieces.push(kinds.len() + c.plan.rails.len());
                for k in kinds
                    .into_iter()
                    .chain(rails)
                    .filter(|k| k.starts_with("Kst"))
                {
                    *used.entry(k).or_default() += 1;
                }
                if let Some(dir) = &out {
                    let name = format!("{}-{target}-{seed:02}.course", sets.join("+"));
                    std::fs::write(dir.join(name), &c.bytes).expect("writes");
                }
            }
            println!(
                "{} {target} {found}/{SEEDS} {with} {spiral} {} {} {} {} {} {}",
                sets.join("+"),
                median(kst),
                median(slides),
                median(tiles),
                median(pieces),
                median(ms.clone()),
                ms.iter().max().expect("seeds")
            );
            println!("    {used:?}");
        }
    }
    let owned = stock(&repo, &["starter_xxl", "action_xxl_skytrax", "ext_skytrax"]);
    for kind in placeable_kinds() {
        if !format!("{kind:?}").starts_with("Kst") {
            continue;
        }
        let ok = (1..=SEEDS)
            .filter(|seed| {
                let made = generate(
                    &owned,
                    std::slice::from_ref(&kind),
                    *seed,
                    Settings::for_target(35),
                    None,
                );
                made.is_ok_and(|g| {
                    g.courses
                        .iter()
                        .all(|c| c.plan.tiles.iter().any(|t| t.kind == kind))
                })
            })
            .count();
        println!("require {kind:?}: {ok}/{SEEDS}");
    }
}
