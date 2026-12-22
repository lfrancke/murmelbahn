//! Reports, for every tile kind, how the flow model and the generator handle
//! it: exits, paths, behaviour in plain words, corpus use, which courses it
//! blocks, whether the generators can place it, and a status. Writes JSON to
//! stdout and, with `--markdown FILE`, a readable overview.
//!
//! Usage: `cargo run --release -p murmelbahn-lib --example piece_report --
//! [--corpus DIR] [--markdown FILE] [--notes FILE]...`
//!
//! `--notes` files are scanned for lines naming a kind, which are listed as
//! open questions for it.

use murmelbahn_lib::app::course::SavedCourse;
use murmelbahn_lib::app::layer::TileKind;
use murmelbahn_lib::generate::build::can_place;
use murmelbahn_lib::generate::catalogue::{Catalogue, Port};
use murmelbahn_lib::generate::flow::{Board, routes};
use murmelbahn_lib::generate::verdict::{Blame, verdict};
use murmelbahn_lib::physical::Element;
use serde::Serialize;
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;

const LAYER_RS: &str = include_str!("../src/app/layer.rs");
const FLOW_RS: &str = include_str!("../src/generate/flow.rs");
const VERDICT_RS: &str = include_str!("../src/generate/verdict.rs");
const MOTIFS_RS: &str = include_str!("../src/generate/search/motifs.rs");
const TILES: &str = include_str!("../../data/tiles.json");
const PATHS: &str = include_str!("../../data/tile_flow.json");
const CATCHES: &str = include_str!("../../data/tile_catches.json");
const NAMES_EN: &str = include_str!("../../frontend/src/lib/piece-names.json");
const NAMES_DE: &str = include_str!("../../frontend/src/lib/piece-names.de.json");

/// Kinds whose behaviour Lars confirmed from the app or the table.
const CONFIRMED: &[&str] = &[
    "Splash",
    "Cascade",
    "Catch",
    "Flip",
    "Transfer",
    "Bridge",
    "Cannon",
    "Catapult",
    "Jumper",
    "Starter",
    "Spinner",
    "MixerSameExits",
    "MixerOffsetExits",
    "ZiplineStart",
    "ZiplineEnd",
    "Trampolin0",
    "Trampolin1",
    "Trampolin2",
    "Lever",
    "Volcano",
    "Turntable",
    "Cross",
];

/// Mechanics known to be missing although the kind has paths.
const KNOWN_GAPS: &[(&str, &str)] = &[
    (
        "Turntable",
        "a marble entering at the bottom level is not modelled (Lars: probably stops or bounces back)",
    ),
    (
        "Splitter",
        "which side the first slow marble drops to and the speed that carries a fast one over are derived, not confirmed",
    ),
    (
        "DipperLeft",
        "needs a run-up: too slow a marble is turned back and a very fast one is thrown; no speed limits modelled",
    ),
    (
        "DipperRight",
        "needs a run-up: too slow a marble is turned back and a very fast one is thrown; no speed limits modelled",
    ),
    (
        "CarouselSameExits",
        "a marble rolling into one of the lower exits (sides 1, 3, 5) is not modelled; no turning time",
    ),
    (
        "CarouselOffsetExits",
        "a marble rolling into an exit is not modelled; no turning time",
    ),
    (
        "MixerSameExits",
        "a marble rolling into a low exit also takes the rotating path; the model cannot tell exit heights apart on one side",
    ),
    (
        "Bridge",
        "only the unfold on the first marble; no bridge travel time",
    ),
];

#[derive(Serialize)]
struct ExitOut {
    side: u8,
    height: f64,
}

#[derive(Serialize)]
struct Piece {
    kind: String,
    name_en: Option<String>,
    name_de: Option<String>,
    status: &'static str,
    exits: Vec<ExitOut>,
    path_source: &'static str,
    paths: Vec<String>,
    behaviour: Vec<String>,
    gaps: Vec<String>,
    start: bool,
    finish: bool,
    one_shot: bool,
    tests: usize,
    corpus_courses: usize,
    corpus_placements: usize,
    blocks_not_modelled: usize,
    model_stops: usize,
    in_sets: Vec<String>,
    generator: bool,
    motifs: Vec<String>,
    questions: Vec<String>,
}

fn kinds() -> Vec<(String, TileKind)> {
    let block = LAYER_RS
        .split("pub enum TileKind {")
        .nth(1)
        .and_then(|rest| rest.split("\n}").next())
        .expect("TileKind enum in layer.rs");
    block
        .lines()
        .map(str::trim)
        .filter(|l| l.starts_with(|c: char| c.is_ascii_uppercase()) && l.ends_with(','))
        .map(|l| l.trim_end_matches(',').to_string())
        .filter_map(|name| {
            serde_json::from_value::<TileKind>(Value::String(name.clone()))
                .ok()
                .map(|k| (name, k))
        })
        .collect()
}

/// Occurrences of `TileKind::{name}` in the test modules of `src`.
fn test_mentions(src: &str, name: &str) -> usize {
    let Some(tests) = src.split("#[cfg(test)]").nth(1) else {
        return 0;
    };
    let needle = format!("TileKind::{name}");
    tests
        .match_indices(&needle)
        .filter(|(i, _)| {
            !tests[i + needle.len()..].starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_')
        })
        .count()
}

/// Motif names (the comment above each motif) that use `name`.
fn motifs_with(name: &str) -> Vec<String> {
    let lib = MOTIFS_RS
        .split("pub(crate) const MOTIFS")
        .nth(1)
        .and_then(|rest| rest.split("\n];").next())
        .unwrap_or("");
    let mut out = Vec::new();
    let mut current: Option<String> = None;
    let mut in_comment = false;
    let needle = format!("TileKind::{name}");
    for line in lib.lines() {
        let t = line.trim();
        if line.starts_with("    // ") {
            if !in_comment {
                let title = t.trim_start_matches("// ");
                current = Some(title.split(':').next().unwrap_or(title).to_string());
            }
            in_comment = true;
            continue;
        }
        in_comment = false;
        if t.starts_with("//") {
            continue;
        }
        let uses = t.match_indices(&needle).any(|(i, _)| {
            !t[i + needle.len()..].starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_')
        }) || (name == "Curve" && t.contains("curve("));
        if uses
            && let Some(c) = &current
            && !out.contains(c)
        {
            out.push(c.clone());
        }
    }
    out
}

fn port(v: &Value) -> String {
    match v {
        Value::Number(n) => n.to_string(),
        Value::String(s) if s.is_empty() => "outside".into(),
        Value::String(s) if s == "M" => "top".into(),
        other => other.to_string(),
    }
}

fn paths(entry: Option<&Value>) -> Vec<String> {
    entry
        .and_then(|e| e.get("transitions"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|t| {
            let (from, to) = (port(&t["from"]), port(&t["to"]));
            let line = match (from.as_str(), to.as_str()) {
                ("outside", to) => format!("start → {to}"),
                (from, "outside") => format!("{from} → finish"),
                (from, to) => format!("{from} → {to}"),
            };
            match (t["state"].as_i64(), t["next"].as_i64()) {
                (Some(s), Some(n)) if s == n => format!("{line} (state {s})"),
                (Some(s), Some(n)) => format!("{line} (state {s}, then {n})"),
                _ => line,
            }
        })
        .collect()
}

fn sides(v: &Value) -> String {
    v.as_array()
        .map(|a| {
            a.iter()
                .map(|s| s.to_string())
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_default()
}

fn num(v: &Value) -> String {
    v.as_f64().map(|f| format!("{f}")).unwrap_or_default()
}

/// The behaviour entries of `tile_catches.json` in plain words.
fn behaviour(entry: &Map<String, Value>) -> (Vec<String>, bool) {
    let mut out = Vec::new();
    let mut once = false;
    if let Some(c) = entry.get("catches").and_then(Value::as_array) {
        let mut by_to: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for e in c {
            by_to
                .entry(format!(
                    "{} between {} and {} above the underside",
                    e["to"],
                    num(&e["low"]),
                    num(&e["high"])
                ))
                .or_default()
                .push(e["side"].to_string());
        }
        for (to, from) in by_to {
            out.push(format!(
                "catches a marble dropping in over side {}, leaves through {to}",
                from.join(", ")
            ));
        }
    }
    if let Some(r) = entry.get("rests") {
        out.push(format!("a marble rolling in at {} comes to rest", sides(r)));
    }
    if let Some(b) = entry.get("bounces") {
        out.push(format!(
            "a marble rolling in at {} runs up and comes back out the same side",
            sides(b)
        ));
    }
    if let Some(t) = entry.get("triggers") {
        out.push(format!(
            "a marble rolling in at {} stays and sets off the release",
            sides(t)
        ));
    }
    if let Some(r) = entry.get("releases") {
        once = true;
        out.push(format!(
            "releases one waiting marble through each of {} (one-shot)",
            sides(r)
        ));
    }
    if let Some(f) = entry.get("fires") {
        once = true;
        let shot = entry.get("shot").map(num).unwrap_or_default();
        out.push(format!(
            "a marble rolling in at {} stops at the magnet, the waiting marble shoots out the opposite side (speed {shot}, one-shot)",
            sides(f)
        ));
    }
    if let Some(t) = entry.get("throw") {
        once = true;
        out.push(format!(
            "in at {} is thrown out over {} at {} u/s, {}° up, from {} above the underside (one-shot)",
            t["from"],
            t["to"],
            num(&t["speed"]),
            num(&t["angle"]),
            num(&t["height"])
        ));
    }
    if let Some(l) = entry.get("lifts").and_then(Value::as_array) {
        for lift in l {
            let mut s = format!(
                "lift: in {} at ground, out {} at +{}",
                lift["from"],
                lift["to"],
                num(&lift["height"])
            );
            if let Some(g) = lift.get("ground") {
                let _ = write!(
                    s,
                    "; with nothing at the top it goes on through {} at {}",
                    lift["to"],
                    num(g)
                );
            }
            if lift["once"].as_bool() == Some(true) {
                once = true;
                s.push_str(" (one-shot)");
            }
            out.push(s);
        }
    }
    if let Some(l) = entry.get("launches").and_then(Value::as_array) {
        for launch in l {
            let mut s = format!(
                "launches out of {} up to +{} into the neighbour",
                launch["side"],
                num(&launch["rise"])
            );
            if launch["once"].as_bool() == Some(true) {
                once = true;
                s.push_str(" (one-shot, spring)");
            }
            out.push(s);
        }
    }
    if let Some(b) = entry.get("bridge") {
        out.push(format!(
            "bridge: in {}, unfolds at {} across {} cells, then a straight; unfold carries the {} marble",
            b["from"],
            b["to"],
            b["cells"],
            b["unfold"].as_str().unwrap_or("?")
        ));
    }
    if let Some(r) = entry.get("rope") {
        once = true;
        out.push(format!(
            "zipline: a marble in at {} knocks the weight off; {} s later the {} {} cells over side {} lets its marble out through {} (one-shot)",
            r["from"],
            num(&r["seconds"]),
            r["end"].as_str().unwrap_or("end"),
            r["cells"],
            r["toward"],
            r["out"]
        ));
    }
    if let Some(t) = entry.get("trampoline") {
        let tilt = t["tilt"].as_f64().unwrap_or(0.0);
        out.push(if tilt == 0.0 {
            format!(
                "trampoline: flat mat at {}, a falling marble bounces on the way it came",
                num(&t["mat"])
            )
        } else {
            format!(
                "trampoline: mat at {} tilted {tilt}° to side 0, a falling marble bounces out over 0",
                num(&t["mat"])
            )
        });
    }
    if let Some(u) = entry.get("upper") {
        out.push(format!(
            "upper deck at {}: straight passes stay on top, other paths drop to the bottom",
            num(u)
        ));
    }
    if let Some(s) = entry.get("start_state") {
        out.push(format!("starts in switch state {s}"));
    }
    if let Some(r) = entry.get("reset_seconds") {
        out.push(format!("resets {} s after a marble", num(r)));
    }
    if let Some(b) = entry.get("boost") {
        out.push(format!(
            "drives the marble out with at least speed {}",
            num(b)
        ));
    }
    (out, once)
}

fn main() {
    let mut args = std::env::args().skip(1);
    let mut corpus = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/test-data").to_string();
    let mut markdown: Option<String> = None;
    let mut notes: Vec<String> = Vec::new();
    while let Some(a) = args.next() {
        match a.as_str() {
            "--corpus" => corpus = args.next().expect("--corpus DIR"),
            "--markdown" => markdown = Some(args.next().expect("--markdown FILE")),
            "--notes" => notes.push(args.next().expect("--notes FILE")),
            other => panic!("unknown argument {other}"),
        }
    }

    let cat = Catalogue::shared();
    let tiles: Map<String, Value> = serde_json::from_str(TILES).expect("tiles.json");
    let flow: Map<String, Value> = serde_json::from_str(PATHS).expect("tile_flow.json");
    let catches: Map<String, Value> = serde_json::from_str(CATCHES).expect("tile_catches.json");
    let en: HashMap<String, String> = serde_json::from_str(NAMES_EN).expect("names");
    let de: HashMap<String, String> = serde_json::from_str(NAMES_DE).expect("names");

    // Corpus: courses and placements per kind, and the kinds verdicts name.
    let mut courses: HashMap<TileKind, usize> = HashMap::new();
    let mut placements: HashMap<TileKind, usize> = HashMap::new();
    let mut not_modelled: HashMap<TileKind, usize> = HashMap::new();
    let mut model_stops: HashMap<TileKind, usize> = HashMap::new();
    if let Ok(dir) = std::fs::read_dir(&corpus) {
        let mut files: Vec<_> = dir
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "course"))
            .collect();
        files.sort();
        for path in files {
            let Ok(course) = SavedCourse::from_path(&path) else {
                continue;
            };
            let board = Board::from_course(&course.course);
            let mut seen = BTreeSet::new();
            for t in &board.tiles {
                *placements.entry(t.kind.clone()).or_default() += 1;
                if seen.insert(format!("{:?}", t.kind)) {
                    *courses.entry(t.kind.clone()).or_default() += 1;
                }
            }
            if let Some(v) = verdict(&board, &routes(&board, cat), cat)
                && v.blame == Blame::Model
                && let Some(kind) = v.kind
            {
                *model_stops.entry(kind.clone()).or_default() += 1;
                if format!("{:?}", v.reason) == "NotModelled" {
                    *not_modelled.entry(kind).or_default() += 1;
                }
            }
        }
    } else {
        eprintln!("{corpus} not present, corpus counts are 0");
    }

    // Sets: which set contains an element the kind consumes.
    let sets_dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../data/sets");
    let mut sets: Vec<(String, Map<String, Value>)> = std::fs::read_dir(sets_dir)
        .expect("data/sets")
        .flatten()
        .filter_map(|e| {
            let v: Value = serde_json::from_slice(&std::fs::read(e.path()).ok()?).ok()?;
            Some((
                v["id"].as_str()?.to_string(),
                v["content"].as_object()?.clone(),
            ))
        })
        .collect();
    sets.sort_by(|a, b| a.0.cmp(&b.0));

    let note_lines: Vec<String> = notes
        .iter()
        .filter_map(|p| std::fs::read_to_string(p).ok())
        .flat_map(|s| s.lines().map(str::to_string).collect::<Vec<_>>())
        .collect();

    // A zipline end has no rules of its own: the start's rope drives it.
    let rope_ends: HashMap<String, (String, u64)> = catches
        .iter()
        .filter_map(|(start, v)| {
            let rope = v.get("rope")?;
            Some((
                rope["end"].as_str()?.to_string(),
                (start.clone(), rope["out"].as_u64()?),
            ))
        })
        .collect();

    let mut pieces = Vec::new();
    for (name, kind) in kinds() {
        let exits: Vec<ExitOut> = tiles
            .get(&name)
            .and_then(|t| t["exits"].as_array())
            .into_iter()
            .flatten()
            .map(|e| ExitOut {
                side: e["side"].as_u64().unwrap_or(0) as u8,
                height: e["height"].as_f64().unwrap_or(0.0),
            })
            .collect();
        let catch = catches.get(&name).and_then(Value::as_object);
        let flow_entry = flow.get(&name);
        let (path_source, path_entry) = match (catch, flow_entry) {
            (Some(c), _) if c.contains_key("transitions") => {
                ("rule", catch.map(|_| &catches[&name]))
            }
            (_, Some(f)) => (
                match f["source"].as_str() {
                    Some("geometry") => "geometry",
                    _ => "rule",
                },
                Some(f),
            ),
            _ => ("none", None),
        };
        let paths = paths(path_entry);
        let (mut behaviour, mut once) = catch.map(behaviour).unwrap_or_default();
        if let Some((start, out)) = rope_ends.get(&name) {
            once = true;
            behaviour.push(format!(
                "zipline end: when the {start}'s weight arrives, its waiting marble leaves through {out} (one-shot)"
            ));
        }
        let spec = cat.get(&kind);
        let start = spec.is_some_and(|s| s.is_start());
        let finish = spec.is_some_and(|s| s.transitions.iter().any(|t| t.to == Port::Outside));
        let used: BTreeSet<u8> = spec
            .map(|s| {
                s.transitions
                    .iter()
                    .flat_map(|t| [t.from, t.to])
                    .chain(s.catches.iter().map(|c| Port::Side(c.to)))
                    .chain(s.releases.iter().map(|r| Port::Side(*r)))
                    .chain(s.rests.iter().map(|r| Port::Side(*r)))
                    .chain(s.bounces.iter().map(|r| Port::Side(*r)))
                    .chain(s.triggers.iter().map(|r| Port::Side(*r)))
                    .chain(s.fires.iter().map(|r| Port::Side(*r)))
                    .chain(s.launches.iter().map(|l| Port::Side(l.side)))
                    .chain(
                        s.throw
                            .iter()
                            .flat_map(|t| [Port::Side(t.from), Port::Side(t.to)]),
                    )
                    .chain(s.rope.iter().map(|r| Port::Side(r.from)))
                    .chain(
                        s.lifts
                            .iter()
                            .flat_map(|l| [Port::Side(l.from), Port::Side(l.to)]),
                    )
                    .filter_map(|p| match p {
                        Port::Side(s) => Some(s),
                        _ => None,
                    })
                    .collect()
            })
            .unwrap_or_default();
        let mut gaps: Vec<String> = KNOWN_GAPS
            .iter()
            .filter(|(k, _)| *k == name)
            .map(|(_, g)| g.to_string())
            .collect();
        let mut unused: Vec<String> = exits
            .iter()
            .filter(|e| !used.contains(&e.side))
            .filter(|e| {
                rope_ends
                    .get(&name)
                    .is_none_or(|(_, out)| u64::from(e.side) != *out)
            })
            .map(|e| e.side.to_string())
            .collect();
        unused.dedup();
        let blocks = not_modelled.get(&kind).copied().unwrap_or(0);
        if blocks > 0 {
            gaps.push(format!(
                "the model stops marbles here as not modelled in {blocks} corpus courses"
            ));
        }
        let modelled_any = !paths.is_empty() || !behaviour.is_empty();
        let path_source = if path_source == "none" && !behaviour.is_empty() {
            "behaviour only"
        } else {
            path_source
        };
        if modelled_any && !unused.is_empty() {
            gaps.push(format!(
                "exit {} is used by no path or behaviour",
                unused.join(", ")
            ));
        }
        let elements = Element::elements_for_tilekind(&kind);
        let element_keys: Vec<String> = elements
            .iter()
            .filter_map(|e| serde_json::to_value(e).ok())
            .filter_map(|v| v.as_str().map(str::to_string))
            .collect();
        let in_sets: Vec<String> = sets
            .iter()
            .filter(|(_, content)| {
                element_keys
                    .iter()
                    .any(|k| content.get(k).and_then(Value::as_i64).unwrap_or(0) > 0)
            })
            .map(|(id, _)| id.clone())
            .collect();
        let status = if matches!(kind, TileKind::None) || (exits.is_empty() && !modelled_any) {
            "n/a"
        } else if !modelled_any {
            "not modelled"
        } else if KNOWN_GAPS.iter().any(|(k, _)| *k == name)
            || ((!unused.is_empty() || blocks > 0) && !CONFIRMED.contains(&name.as_str()))
        {
            "partial"
        } else if CONFIRMED.contains(&name.as_str()) {
            "confirmed"
        } else {
            "modelled"
        };
        let label_en = en.get(&name).cloned();
        let questions: Vec<String> = note_lines
            .iter()
            .filter(|l| l.contains('?') || l.starts_with("## "))
            .filter(|l| {
                let mentions = |w: &str| {
                    l.match_indices(w).any(|(i, _)| {
                        !l[..i].ends_with(|c: char| c.is_ascii_alphanumeric())
                            && !l[i + w.len()..].starts_with(|c: char| c.is_ascii_alphanumeric())
                    })
                };
                mentions(&name) || label_en.as_deref().is_some_and(&mentions)
            })
            .map(|l| {
                l.trim()
                    .trim_start_matches(['-', '#', '*', ' '])
                    .to_string()
            })
            .filter(|l| !l.is_empty())
            .collect();
        pieces.push(Piece {
            name_en: label_en,
            name_de: de.get(&name).cloned(),
            status,
            exits,
            path_source,
            paths,
            behaviour,
            gaps,
            start,
            finish,
            one_shot: once,
            tests: test_mentions(FLOW_RS, &name) + test_mentions(VERDICT_RS, &name),
            corpus_courses: courses.get(&kind).copied().unwrap_or(0),
            corpus_placements: placements.get(&kind).copied().unwrap_or(0),
            blocks_not_modelled: blocks,
            model_stops: model_stops.get(&kind).copied().unwrap_or(0),
            in_sets,
            generator: can_place(&kind),
            motifs: motifs_with(&name),
            questions,
            kind: name,
        });
    }

    let rank = |s: &str| match s {
        "not modelled" => 0,
        "partial" => 1,
        "modelled" => 2,
        "confirmed" => 3,
        _ => 4,
    };
    pieces.sort_by(|a, b| {
        rank(a.status)
            .cmp(&rank(b.status))
            .then(b.corpus_courses.cmp(&a.corpus_courses))
            .then(a.kind.cmp(&b.kind))
    });

    println!(
        "{}",
        serde_json::to_string_pretty(&pieces).expect("serialisable")
    );
    if let Some(path) = markdown {
        std::fs::write(&path, render_markdown(&pieces)).expect("write markdown");
    }
}

fn yes(b: bool) -> &'static str {
    if b { "yes" } else { "" }
}

fn render_markdown(pieces: &[Piece]) -> String {
    let mut md = String::from("# How each piece is modelled\n\n");
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for p in pieces {
        *counts.entry(p.status).or_default() += 1;
    }
    let _ = writeln!(
        md,
        "{}\n",
        counts
            .iter()
            .map(|(s, n)| format!("{s}: {n}"))
            .collect::<Vec<_>>()
            .join(" · ")
    );
    md.push_str("## Gaps for the generator\n\nIn at least one set, but the generator cannot place it, most used in the corpus first:\n\n");
    let mut gaps: Vec<&Piece> = pieces
        .iter()
        .filter(|p| !p.in_sets.is_empty() && !p.generator && p.status != "n/a")
        .collect();
    gaps.sort_by_key(|p| std::cmp::Reverse(p.corpus_courses));
    for p in &gaps {
        let _ = writeln!(
            md,
            "- **{}** ({}): {}, in {} sets, {} corpus courses",
            p.kind,
            p.name_en.as_deref().unwrap_or("-"),
            p.status,
            p.in_sets.len(),
            p.corpus_courses
        );
    }
    md.push_str("\nNot modelled but used in corpus courses:\n\n");
    for p in pieces
        .iter()
        .filter(|p| p.status == "not modelled" && p.corpus_courses > 0)
    {
        let _ = writeln!(
            md,
            "- **{}**: {} courses, blocks {}",
            p.kind, p.corpus_courses, p.blocks_not_modelled
        );
    }
    md.push_str("\n## All pieces\n\n| Kind | Name | Status | Corpus courses | Blocks | Sets | Generator |\n|---|---|---|---|---|---|---|\n");
    for p in pieces {
        let _ = writeln!(
            md,
            "| {} | {} | {} | {} | {} | {} | {} |",
            p.kind,
            p.name_de.as_deref().or(p.name_en.as_deref()).unwrap_or(""),
            p.status,
            p.corpus_courses,
            p.blocks_not_modelled,
            p.in_sets.len(),
            yes(p.generator)
        );
    }
    md.push_str("\n## Per piece\n");
    for p in pieces {
        let _ = writeln!(
            md,
            "\n### {} ({} / {}): {}\n",
            p.kind,
            p.name_en.as_deref().unwrap_or("-"),
            p.name_de.as_deref().unwrap_or("-"),
            p.status
        );
        let exits = p
            .exits
            .iter()
            .map(|e| format!("{} at {}", e.side, e.height))
            .collect::<Vec<_>>()
            .join(", ");
        let _ = writeln!(
            md,
            "- Exits: {}",
            if exits.is_empty() { "none" } else { &exits }
        );
        let _ = writeln!(
            md,
            "- Paths ({}): {}",
            p.path_source,
            if p.paths.is_empty() {
                "none".to_string()
            } else {
                p.paths.join(", ")
            }
        );
        for b in &p.behaviour {
            let _ = writeln!(md, "- {b}");
        }
        for g in &p.gaps {
            let _ = writeln!(md, "- Gap: {g}");
        }
        let _ = writeln!(
            md,
            "- Corpus: {} courses, {} placements, blocks {} (not modelled), model stops here in {}",
            p.corpus_courses, p.corpus_placements, p.blocks_not_modelled, p.model_stops
        );
        let _ = writeln!(
            md,
            "- Generator: {}{}",
            if p.generator { "yes" } else { "no" },
            if p.motifs.is_empty() {
                String::new()
            } else {
                format!(", motifs: {}", p.motifs.join(", "))
            }
        );
        let _ = writeln!(
            md,
            "- Tests mentioning it: {}; in sets: {}",
            p.tests,
            if p.in_sets.is_empty() {
                "none".to_string()
            } else {
                p.in_sets.join(", ")
            }
        );
        for q in &p.questions {
            let _ = writeln!(md, "- Open: {q}");
        }
    }
    md
}
