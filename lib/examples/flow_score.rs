//! Rolls one marble out of every start of every corpus course through the flow
//! model and reports how many reach a finish, how many come to rest on
//! purpose, why the others stop, and which unmodelled pieces block the most
//! courses.
//!
//! The share of courses that run counts a course once a single marble ends on
//! purpose. The strict share wants every marble to finish, rest on purpose or
//! set off a release. Courses without a start are in neither.
//!
//! Usage: `cargo run --release -p murmelbahn-lib --example flow_score [DIR]...`

use murmelbahn_lib::app::course::SavedCourse;
use murmelbahn_lib::app::layer::TileKind;
use murmelbahn_lib::generate::catalogue::Catalogue;
use murmelbahn_lib::generate::flow::{Board, Outcome, Stop, routes};
use std::collections::{BTreeMap, BTreeSet, HashMap};

fn main() {
    // BOUNCES="Catch:0,Cascade:0" tries bounce-back rules without editing
    // data/tile_catches.json.
    let mut catalogue = Catalogue::load();
    if let Ok(spec) = std::env::var("BOUNCES") {
        for item in spec.split(',').filter(|s| !s.is_empty()) {
            let (kind, sides) = item.split_once(':').expect("KIND:SIDES");
            let kind: TileKind =
                serde_json::from_value(serde_json::Value::String(kind.into())).expect("tile kind");
            let sides = sides.split('+').map(|s| s.parse().expect("side")).collect();
            catalogue.set_bounces(&kind, sides);
        }
    }
    // PHYSICS="start=0.6,tile=0.04,rail=0.004,bounce=0.8,caught=0.6,lift=0.6,release=0.6,trampoline=0.7"
    // tries other speed constants.
    if let Ok(spec) = std::env::var("PHYSICS") {
        let p = &mut catalogue.physics;
        for item in spec.split(',').filter(|s| !s.is_empty()) {
            let (key, value) = item.split_once('=').expect("KEY=VALUE");
            let value: f32 = value.parse().expect("number");
            match key {
                "start" => p.start = value,
                "tile" => p.tile_friction = value,
                "rail" => p.rail_friction = value,
                "bounce" => p.bounce_keep = value,
                "caught" => p.caught = value,
                "lift" => p.lift = value,
                "release" => p.release = value,
                "landing" => p.landing_keep = value,
                "trampoline" => p.trampoline_keep = value,
                other => panic!("unknown physics key {other}"),
            }
        }
    }
    let mut dirs: Vec<String> = std::env::args().skip(1).collect();
    if dirs.is_empty() {
        dirs.push(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/test-data").to_string());
    }
    for dir in &dirs {
        println!("== {dir}");
        score(dir, &catalogue);
    }
}

fn score(dir: &str, cat: &Catalogue) {
    let mut paths: Vec<_> = std::fs::read_dir(dir)
        .expect("corpus dir")
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "course"))
        .collect();
    paths.sort();

    let (mut courses, mut with_start, mut course_ok, mut strict) = (0, 0, 0, 0);
    let (mut starts, mut finished, mut resting, mut triggering) = (0, 0, 0, 0);
    let (mut freed, mut freed_finished) = (0, 0);
    let (mut marbles, mut marbles_finished) = (0, 0);
    let (mut flying, mut flying_finished) = (0, 0);
    let mut per_start: BTreeMap<usize, usize> = BTreeMap::new();
    let (mut coverage_first, mut coverage_all, mut covered_courses) = (0.0, 0.0, 0);
    let only = std::env::var("COURSE").ok();
    let mut reasons: BTreeMap<&'static str, usize> = BTreeMap::new();
    let mut blocking: HashMap<String, usize> = HashMap::new();
    for path in &paths {
        let Ok(course) = SavedCourse::from_path(path) else {
            continue;
        };
        courses += 1;
        let board = Board::from_course(&course.course);
        let runs = routes(&board, cat);
        if runs.is_empty() {
            continue;
        }
        with_start += 1;
        strict += usize::from(
            runs.iter()
                .all(|(_, r)| r.ends_on_purpose() || r.outcome == Outcome::Released),
        );

        // Share of pieces with exits that any marble passes, for the first
        // marble of each start (with what it releases) and for all marbles.
        let pieces: BTreeSet<usize> = (0..board.tiles.len())
            .filter(|&i| {
                cat.get(&board.tiles[i].kind)
                    .is_some_and(|s| !s.exits.is_empty())
            })
            .collect();
        let mut first: BTreeSet<usize> = BTreeSet::new();
        for (i, (_, run)) in runs.iter().enumerate() {
            let from_first = match run.released_by {
                Some(by) => first.contains(&by),
                None => run.sequence == 0,
            };
            if from_first {
                first.insert(i);
            }
        }
        let visited = |include: &dyn Fn(usize) -> bool| -> f64 {
            let tiles: BTreeSet<usize> = runs
                .iter()
                .enumerate()
                .filter(|(i, _)| include(*i))
                .flat_map(|(_, (_, r))| r.steps.iter().map(|s| s.tile))
                .filter(|t| pieces.contains(t))
                .collect();
            tiles.len() as f64 / pieces.len().max(1) as f64
        };
        let (cov_first, cov_all) = (visited(&|i| first.contains(&i)), visited(&|_| true));
        if !pieces.is_empty() {
            coverage_first += cov_first;
            coverage_all += cov_all;
            covered_courses += 1;
        }
        let mut sequences: BTreeMap<usize, usize> = BTreeMap::new();
        for (start, run) in &runs {
            if run.released_by.is_none() {
                *sequences.entry(*start).or_default() += 1;
            }
            marbles += 1;
            marbles_finished += usize::from(run.outcome == Outcome::Finished);
            if run.steps.iter().any(|s| s.flight) {
                flying += 1;
                flying_finished += usize::from(run.outcome == Outcome::Finished);
            }
        }
        for n in sequences.values() {
            *per_start.entry(*n).or_default() += 1;
        }
        let name = path.file_stem().unwrap().to_string_lossy();
        if only.as_deref() == Some(name.as_ref()) {
            println!(
                "{name}: {} marbles, coverage {:.0}% with the first marble per start, {:.0}% with all",
                runs.len(),
                cov_first * 100.0,
                cov_all * 100.0
            );
        }

        let mut course_blockers = BTreeSet::new();
        let mut complete = false;
        for (_, run) in &runs {
            if run.released_by.is_none() && run.sequence > 0 {
                if run.outcome == Outcome::Finished {
                    complete = true;
                }
                continue;
            }
            if run.released_by.is_some() {
                freed += 1;
                if run.outcome == Outcome::Finished {
                    freed_finished += 1;
                    complete = true;
                }
                continue;
            }
            starts += 1;
            match (&run.outcome, &run.stop) {
                (Outcome::Released, _) => {
                    triggering += 1;
                }
                (Outcome::Finished, _) => {
                    finished += 1;
                    complete = true;
                }
                (Outcome::Rest | Outcome::Looped, None) => {
                    resting += 1;
                    complete = true;
                }
                (_, Some(stop)) => {
                    *reasons.entry(reason_name(stop)).or_default() += 1;
                    if let Stop::NotModelled { kind } = stop {
                        course_blockers.insert(format!("{kind:?}"));
                    }
                }
                (_, None) => *reasons.entry("unexplained").or_default() += 1,
            }
        }
        course_ok += usize::from(complete);
        if !complete {
            for kind in course_blockers {
                *blocking.entry(kind).or_default() += 1;
            }
        }
    }
    println!(
        "{courses} courses, {with_start} with a start, {course_ok} where a marble finishes or rests on purpose"
    );
    let share = |n: usize| n as f64 / with_start.max(1) as f64 * 100.0;
    println!(
        "of courses with a start: {:.1}% run, {strict} ({:.1}%) with every marble ending on purpose",
        share(course_ok),
        share(strict)
    );
    println!(
        "{starts} starts: {finished} finish, {resting} come to rest on purpose, {triggering} set off a release"
    );
    println!("{freed} released marbles, {freed_finished} of them finish");
    println!("{marbles} marbles in all, {marbles_finished} of them finish");
    println!("{flying} marbles fly off an open side, {flying_finished} of them finish");
    println!(
        "marbles per start: {}",
        per_start
            .iter()
            .map(|(n, c)| format!("{n}: {c}"))
            .collect::<Vec<_>>()
            .join(", ")
    );
    println!(
        "coverage over {covered_courses} courses: {:.1}% with the first marble per start, {:.1}% with all",
        coverage_first / covered_courses.max(1) as f64 * 100.0,
        coverage_all / covered_courses.max(1) as f64 * 100.0
    );
    println!("why the other starts stop:");
    for (reason, n) in &reasons {
        println!("  {reason}: {n}");
    }
    let mut ranked: Vec<_> = blocking.into_iter().collect();
    ranked.sort_by_key(|(k, n)| (std::cmp::Reverse(*n), k.clone()));
    println!("unmodelled pieces by courses they block (no start completes):");
    for (kind, n) in ranked.iter().take(25) {
        println!("  {n:4} {kind}");
    }
}

fn reason_name(stop: &Stop) -> &'static str {
    match stop {
        Stop::NotModelled { .. } => "piece not modelled",
        Stop::NothingAttached { .. } => "nothing attached",
        Stop::HeightMismatch { .. } => "height mismatch",
        Stop::RailEnd => "rail end without a piece",
        Stop::TooSlow { .. } => "too slow to get there",
        Stop::StuckOnTrampoline { .. } => "rolls back onto a trampoline",
        Stop::Fall => "fall with nothing below",
        Stop::Loop => "loop",
        Stop::Waiting { .. } => "waits for more marbles",
        Stop::RestBeforeFinish { .. } => "rest before an unreached finish",
        Stop::Collision { .. } => "collision with another marble",
    }
}
